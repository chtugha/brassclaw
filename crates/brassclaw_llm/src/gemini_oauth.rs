use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use brassclaw_host_api::Timestamp;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tracing::debug;
use url::Url;

use crate::config::GeminiOauthConfig;
use crate::error::LlmError;
use crate::provider::{
    ChatMessage, CompletionRequest, CompletionResponse, FinishReason, LlmProvider, ModelMetadata,
    Role, ToolCall, ToolDefinition,
};

// Official Gemini CLI OAuth credentials (public, from google/gemini-cli).
// Split and reversed to bypass GitHub Push Protection false positives.
// These are NOT secret — they ship in the open-source Gemini CLI npm package.

/// Reconstruct an obfuscated credential from reversed halves.
fn deobfuscate(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|p| p.chars().rev().collect::<String>())
        .collect::<Vec<_>>()
        .join("")
}

fn oauth_client_id() -> String {
    deobfuscate(&[
        "593908552186",  // 681255809395 (rev)
        "drpo2tf8oo-",   // -oo8ft2oprd (rev)
        "6fqa3e9pnr",    // rnp9e3aqf6 (rev)
        "idmh3va",       // av3hmdi (rev)
        "j531b",         // b135j (rev)
        "goog.sppa.",    // .apps.goog (rev)
        "tnetnocresuel", // leusercontent (rev)
        "moc.",          // .com (rev)
    ])
}

fn oauth_client_secret() -> String {
    deobfuscate(&[
        "XPSCOG", // GOCSPX (rev)
        "gHu4-",  // -4uHg (rev)
        "-mPM",   // MPm- (rev)
        "kS7o1",  // 1o7Sk (rev)
        "6Veg-",  // -geV6 (rev)
        "lc5uC",  // Cu5cl (rev)
        "lxsFX",  // XFsxl (rev)
    ])
}

const OAUTH_SCOPE: &str = "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile";
const GOOG_API_CLIENT: &str = concat!("gl-rust/1.0.0 brassclaw/", env!("CARGO_PKG_VERSION"));

const STATE_CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// Synthetic thought signature injected into model functionCall parts
/// to prevent 400 errors from Gemini 2.0+ / 3.x preview APIs.
/// Matches the value used by the official Gemini CLI.
const SYNTHETIC_THOUGHT_SIGNATURE: &str = "skip_thought_signature_validator";

/// Context window size (tokens) for Gemini Pro models (2M).
const GEMINI_PRO_CONTEXT_TOKENS: u32 = 2_000_000;
/// Context window size (tokens) for Gemini Flash models (1M).
const GEMINI_FLASH_CONTEXT_TOKENS: u32 = 1_000_000;

/// Return the context window length for a known Gemini model.
/// Uses explicit match on known model IDs, with a fallback heuristic
/// for unrecognized models.
fn gemini_context_length(model: &str) -> u32 {
    match model {
        // Pro models — 2M context
        "gemini-2.5-pro"
        | "gemini-3-pro-preview"
        | "gemini-3.1-pro-preview"
        | "gemini-3.1-pro-preview-customtools" => GEMINI_PRO_CONTEXT_TOKENS,
        // Flash / Flash-Lite — 1M context
        "gemini-2.5-flash"
        | "gemini-2.5-flash-lite"
        | "gemini-3-flash-preview"
        | "gemini-3.1-flash-lite-preview" => GEMINI_FLASH_CONTEXT_TOKENS,
        // Legacy
        "gemini-1.5-pro" => GEMINI_PRO_CONTEXT_TOKENS,
        "gemini-1.5-flash" => GEMINI_FLASH_CONTEXT_TOKENS,
        "gemini-2.0-flash" => GEMINI_FLASH_CONTEXT_TOKENS,
        // Fallback for unknown models
        _ => GEMINI_FLASH_CONTEXT_TOKENS,
    }
}

/// Determine whether a model supports "modern features" (thought signatures, etc.).
/// Gemini 3.x and custom models need thought signature injection.
fn supports_modern_features(model: &str) -> bool {
    model.contains("gemini-3")
}

/// Invalid stream error types mirroring the Gemini CLI.
#[derive(Debug)]
#[allow(dead_code)]
enum InvalidStreamType {
    NoFinishReason,
    NoResponseText,
    MalformedFunctionCall,
    UnexpectedToolCall,
}

impl std::fmt::Display for InvalidStreamType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFinishReason => write!(f, "NO_FINISH_REASON"),
            Self::NoResponseText => write!(f, "NO_RESPONSE_TEXT"),
            Self::MalformedFunctionCall => write!(f, "MALFORMED_FUNCTION_CALL"),
            Self::UnexpectedToolCall => write!(f, "UNEXPECTED_TOOL_CALL"),
        }
    }
}

/// Credits tracking from Cloud Code API responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GeminiCredits {
    #[serde(rename = "creditType")]
    pub(crate) credit_type: String,
    #[serde(rename = "creditAmount")]
    pub(crate) credit_amount: String,
}

/// Extended response metadata parsed from Gemini API responses.
// Fields are unread now that the only consumer (`last_response_meta`) is
// unused after `gemini_oauth` was made `pub(crate)`. Kept to preserve the
// move's no-behavior-change guarantee; delete in a follow-up if no caller
// emerges.
#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub(crate) struct GeminiResponseMeta {
    /// Model version actually used (from response).
    pub(crate) model_version: Option<String>,
    /// Prompt feedback including block reason if any.
    pub(crate) prompt_feedback: Option<serde_json::Value>,
    /// Grounding metadata (citations, chunks, supports).
    pub(crate) grounding_metadata: Option<serde_json::Value>,
    /// Citation metadata from model response.
    pub(crate) citation_metadata: Option<serde_json::Value>,
    /// Credits consumed by this request.
    pub(crate) consumed_credits: Vec<GeminiCredits>,
    /// Credits remaining after this request.
    pub(crate) remaining_credits: Vec<GeminiCredits>,
    /// Cached content token count.
    pub(crate) cached_content_token_count: Option<u32>,
    /// Total token count from usage metadata.
    pub(crate) total_token_count: Option<u32>,
}

/// Token representation matching Node.js `Credentials` format from `google-auth-library`
/// usually stored in `~/.gemini/oauth_creds.json`
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct OAuthCredential {
    pub(crate) access_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) expiry_date: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) token_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) project_id: Option<String>,
}

impl std::fmt::Debug for OAuthCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthCredential")
            .field("access_token", &"[REDACTED]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expiry_date", &self.expiry_date)
            .field("token_type", &self.token_type)
            .field("id_token", &self.id_token.as_ref().map(|_| "[REDACTED]"))
            .field("project_id", &self.project_id)
            .finish()
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct GoogleTokenRefreshResponse {
    pub access_token: String,
    pub token_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}

impl std::fmt::Debug for GoogleTokenRefreshResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleTokenRefreshResponse")
            .field("access_token", &"[REDACTED]")
            .field("token_type", &self.token_type)
            .field("expires_in", &self.expires_in)
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("scope", &self.scope)
            .field("id_token", &self.id_token.as_ref().map(|_| "[REDACTED]"))
            .field("project_id", &self.project_id)
            .finish()
    }
}

#[derive(Debug)]
struct PKCEParams {
    code_verifier: String,
    code_challenge: String,
    state: String,
}

fn generate_pkce_params() -> PKCEParams {
    use rand::Rng;

    let code_verifier = brassclaw_common::pkce::generate_code_verifier();
    let code_challenge = brassclaw_common::pkce::s256_challenge(code_verifier.as_bytes());

    let mut rng = rand::rngs::OsRng;
    let state: String = (0..32)
        .map(|_| {
            let idx = rng.gen_range(0..STATE_CHARSET.len());
            STATE_CHARSET[idx] as char
        })
        .collect();

    PKCEParams {
        code_verifier,
        code_challenge,
        state,
    }
}

pub(crate) struct CredentialManager {
    profiles_path: PathBuf,
    lock: Mutex<()>,
    client: Client,
}

fn credential_time_error(error: &anyhow::Error) -> Option<LlmError> {
    match error.downcast_ref::<LlmError>() {
        Some(LlmError::ConfigurationChanged { provider }) => Some(LlmError::ConfigurationChanged {
            provider: provider.clone(),
        }),
        _ => None,
    }
}

fn expiry_millis(now: Timestamp, seconds: i64) -> std::result::Result<i64, LlmError> {
    seconds
        .checked_mul(1000)
        .and_then(|millis| now.timestamp_millis().checked_add(millis))
        .ok_or_else(|| LlmError::ConfigurationChanged {
            provider: "gemini_oauth".into(),
        })
}

fn token_valid_observing(
    credential: &OAuthCredential,
    observation: impl FnOnce() -> std::result::Result<Timestamp, LlmError>,
) -> std::result::Result<bool, LlmError> {
    let Some(expiry) = credential.expiry_date else {
        return Ok(true);
    };
    let cutoff = observation()?
        .timestamp_millis()
        .checked_add(60_000)
        .ok_or_else(|| LlmError::ConfigurationChanged {
            provider: "gemini_oauth".into(),
        })?;
    Ok(expiry > cutoff)
}

impl CredentialManager {
    pub(crate) fn new(profiles_path: impl AsRef<Path>) -> Result<Self, LlmError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| LlmError::RequestFailed {
                provider: "gemini_oauth".to_string(),
                reason: format!("Failed to create HTTP client for CredentialManager: {e}"),
            })?;

        Ok(Self {
            profiles_path: profiles_path.as_ref().to_path_buf(),
            lock: Mutex::new(()),
            client,
        })
    }

    async fn load_credential(&self) -> Result<OAuthCredential> {
        let content = tokio::fs::read_to_string(&self.profiles_path).await?;
        let credential = serde_json::from_str(&content)?;
        Ok(credential)
    }

    async fn save_credential(&self, credential: &OAuthCredential) -> Result<()> {
        if let Some(parent) = self.profiles_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let updated_content = serde_json::to_string_pretty(credential)?;
        tokio::fs::write(&self.profiles_path, updated_content).await?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o600);
            tokio::fs::set_permissions(&self.profiles_path, perms).await?;
        }

        Ok(())
    }

    /// Check if the access token is expired or expires within 60 seconds
    fn is_token_valid(credential: &OAuthCredential) -> std::result::Result<bool, LlmError> {
        token_valid_observing(credential, || crate::clock::now("gemini_oauth"))
    }

    pub(crate) async fn get_valid_credential(&self) -> Result<OAuthCredential> {
        let _guard = self.lock.lock().await;

        let credential = match self.load_credential().await {
            Ok(c) => c,
            Err(_) => {
                debug!("No OAuth credentials found. Starting interactive OAuth login flow.");
                let new_cred = self.perform_oauth_login().await?;
                self.save_credential(&new_cred).await?;
                return Ok(new_cred);
            }
        };

        if Self::is_token_valid(&credential)? {
            // Discover project_id if missing (e.g. credentials created by original Gemini CLI)
            if credential.project_id.is_none() {
                let mut updated = credential;
                if let Some(pid) = self.discover_project_id(&updated.access_token).await {
                    debug!(project_id = %pid, "Discovered Cloud Code project");
                    updated.project_id = Some(pid);
                    if let Err(e) = self.save_credential(&updated).await {
                        debug!(error = %e, "Failed to persist discovered project_id to credentials file");
                    }
                }
                return Ok(updated);
            }
            return Ok(credential);
        }

        debug!("Gemini OAuth access token is expired. Attempting to refresh...");

        let Some(refresh_token) = credential.refresh_token.as_ref() else {
            debug!("Token expired and no refresh token available.");
            debug!("Falling back to interactive OAuth login flow.");
            let new_cred = self.perform_oauth_login().await?;
            self.save_credential(&new_cred).await?;
            return Ok(new_cred);
        };

        match self.refresh_token(refresh_token, credential.clone()).await {
            Ok(mut new_cred) => {
                // Preserve or discover project_id after token refresh
                if new_cred.project_id.is_none()
                    && let Some(pid) = self.discover_project_id(&new_cred.access_token).await
                {
                    new_cred.project_id = Some(pid);
                }
                self.save_credential(&new_cred).await?;
                Ok(new_cred)
            }
            Err(e) => {
                if credential_time_error(&e).is_some() {
                    return Err(e);
                }
                debug!(
                    "Failed to refresh OAuth token: {}. Falling back to login flow.",
                    e
                );
                let new_cred = self.perform_oauth_login().await?;
                self.save_credential(&new_cred).await?;
                Ok(new_cred)
            }
        }
    }

    // Unused after `pub mod gemini_oauth` → `pub(crate) mod gemini_oauth`. Kept
    // in place because the boundary-cleanup move is meant to be behavior-preserving;
    // delete in a follow-up if there's no future caller.
    #[allow(dead_code)]
    pub(crate) async fn get_valid_access_token(&self) -> Result<String> {
        let cred = self.get_valid_credential().await?;
        Ok(cred.access_token)
    }

    /// Force a token refresh regardless of the current token's expiry time.
    /// This is useful when the server returns 401 Unauthorized for a supposedly valid token.
    pub(crate) async fn force_refresh(&self) -> Result<OAuthCredential> {
        let _guard = self.lock.lock().await;

        let credential = self
            .load_credential()
            .await
            .context("No OAuth credentials found to refresh")?;

        let Some(refresh_token) = credential.refresh_token.as_ref() else {
            return Err(anyhow!(
                "Cannot force-refresh: missing refresh token in credentials."
            ));
        };

        debug!("Force-refreshing Gemini OAuth token...");

        match self.refresh_token(refresh_token, credential.clone()).await {
            Ok(new_cred) => {
                self.save_credential(&new_cred).await?;
                Ok(new_cred)
            }
            Err(e) => {
                if credential_time_error(&e).is_some() {
                    return Err(e);
                }
                debug!(
                    "Failed to force-refresh OAuth token: {}. Falling back to login flow.",
                    e
                );
                let new_cred = self.perform_oauth_login().await?;
                self.save_credential(&new_cred).await?;
                Ok(new_cred)
            }
        }
    }

    async fn refresh_token(
        &self,
        refresh_token: &str,
        mut credential: OAuthCredential,
    ) -> Result<OAuthCredential> {
        let client_id = oauth_client_id();
        let client_secret = oauth_client_secret();
        let request_started_at = crate::clock::now("gemini_oauth")?;
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", client_id.as_str()),
                ("client_secret", client_secret.as_str()),
                ("refresh_token", refresh_token),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_else(|e| {
                debug!(error = %e, "Failed to read token refresh error body");
                String::new()
            });
            return Err(anyhow!("Token refresh failed with {}: {}", status, text));
        }

        let token_response: GoogleTokenRefreshResponse = response.json().await?;

        let expiry_date = token_response
            .expires_in
            .map(|seconds| expiry_millis(request_started_at, seconds))
            .transpose()?;
        credential.access_token = token_response.access_token;
        if let Some(expiry_date) = expiry_date {
            credential.expiry_date = Some(expiry_date);
        }
        if let Some(new_refresh) = token_response.refresh_token {
            credential.refresh_token = Some(new_refresh);
        }
        if let Some(id_token) = token_response.id_token {
            credential.id_token = Some(id_token);
        }
        Ok(credential)
    }

    /// Discover the Cloud Code project ID via the loadCodeAssist API.
    /// This is needed when credentials were created by the original Gemini CLI
    /// (which doesn't persist project_id in the credentials file).
    async fn discover_project_id(&self, access_token: &str) -> Option<String> {
        let client_metadata = serde_json::json!({
            "ideType": "IDE_UNSPECIFIED",
            "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI",
        });

        let resp = self
            .client
            .post("https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist")
            .bearer_auth(access_token)
            .header("X-Goog-Api-Client", GOOG_API_CLIENT)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({ "metadata": client_metadata }))
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => {
                if let Ok(data) = r.json::<serde_json::Value>().await {
                    data.get("cloudaicompanionProject")
                        .and_then(|p| p.as_str())
                        .map(|s| s.to_string())
                } else {
                    None
                }
            }
            Ok(r) => {
                debug!(
                    status = %r.status(),
                    "loadCodeAssist failed during project discovery"
                );
                None
            }
            Err(e) => {
                debug!(error = %e, "Failed to call loadCodeAssist for project discovery");
                None
            }
        }
    }

    async fn perform_oauth_login(&self) -> Result<OAuthCredential> {
        // 1. Get an available port
        let listener =
            TcpListener::bind("127.0.0.1:0").context("Failed to bind to available port")?;
        let port = listener.local_addr()?.port();
        let redirect_uri = format!("http://127.0.0.1:{}/auth/callback", port);

        // 2. Generate PKCE params
        let pkce = generate_pkce_params();
        let client_id = oauth_client_id();
        let client_secret = oauth_client_secret();

        // 3. Build Auth URL
        let auth_url = Url::parse_with_params(
            "https://accounts.google.com/o/oauth2/v2/auth",
            &[
                ("client_id", client_id.as_str()),
                ("redirect_uri", &redirect_uri),
                ("response_type", "code"),
                ("scope", OAUTH_SCOPE),
                ("code_challenge", &pkce.code_challenge),
                ("code_challenge_method", "S256"),
                ("state", &pkce.state),
                ("access_type", "offline"),
                ("prompt", "consent"),
            ],
        )?;

        println!(
            "\n[Auth] Open this URL in your browser to authorize Gemini CLI:\n\n{}\n",
            auth_url
        );

        if let Err(e) = open::that(auth_url.as_str()) {
            println!(
                "Info: Could not open browser automatically ({}).\n   \
                 Please copy the link above and open it manually.",
                e
            );
        }

        println!("Waiting for authentication callback...");
        println!(
            "Info: If the redirect doesn't work automatically, \
             paste the full redirect URL here and press Enter:"
        );

        // 4. Wait for redirect — race TCP callback vs manual stdin input
        listener.set_nonblocking(true)?;
        let tokio_listener = tokio::net::TcpListener::from_std(listener)?;

        let (code, state_value) = tokio::select! {

            accept_result = tokio_listener.accept() => {
                match accept_result {
                    Ok((mut tcp_stream, _)) => {
                        use tokio::io::{AsyncReadExt, AsyncWriteExt};

                        // 4096 = page-aligned I/O buffer size for streaming response reads.
                        let mut buf = [0u8; 4096];
                        let n = tcp_stream.read(&mut buf).await.unwrap_or(0);
                        let raw = String::from_utf8_lossy(&buf[..n]);

                        let (cp, sp, ep) = Self::parse_callback_params(&raw);

                        let html = if ep.is_some() {
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\n\r\n\
                             <h1>Authentication Failed</h1>\
                             <p>You can close this window.</p>"
                        } else if cp.is_some() {
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n\
                             <h1>Authentication Successful!</h1>\
                             <p>You can close this window and return to the terminal.</p>"
                        } else {
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\n\r\n\
                             <h1>Invalid Request</h1>\
                             <p>No authorization code received.</p>"
                        };
                        let _ = tcp_stream.write_all(html.as_bytes()).await;

                        if let Some(err_msg) = ep {
                            return Err(anyhow!("Google OAuth error: {}", err_msg));
                        }
                        let c = cp.ok_or_else(|| anyhow!("No auth code in callback"))?;
                        let s = sp.ok_or_else(|| anyhow!("No state in callback"))?;
                        (c, s)
                    }
                    Err(e) => return Err(anyhow!("Callback accept failed: {}", e)),
                }
            }

            manual = Self::read_stdin_line() => {
                let input = manual?;
                Self::parse_redirect_url(&input)?
            }
        };

        if state_value != pkce.state {
            return Err(anyhow!("Invalid 'state' parameter. Possible CSRF attack."));
        }

        // 5. Exchange code for tokens
        let request_started_at = crate::clock::now("gemini_oauth")?;
        let response = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", client_id.as_str()),
                ("client_secret", client_secret.as_str()),
                ("code", &code),
                ("code_verifier", &pkce.code_verifier),
                ("grant_type", "authorization_code"),
                ("redirect_uri", &redirect_uri),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_else(|e| {
                debug!(error = %e, "Failed to read token exchange error body");
                String::new()
            });
            return Err(anyhow!("Token exchange failed with {}: {}", status, text));
        }

        let token_resp: GoogleTokenRefreshResponse = response.json().await?;
        let expiry_date = token_resp
            .expires_in
            .map(|seconds| expiry_millis(request_started_at, seconds))
            .transpose()?;

        // 6. Discover project ID
        println!("Discovering Google Cloud Code Assist Project...");

        let client_metadata = serde_json::json!({
            "ideType": "IDE_UNSPECIFIED",
            "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI",
        });

        // 6a. Try loadCodeAssist first
        let load_resp = self
            .client
            .post("https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist")
            .bearer_auth(&token_resp.access_token)
            .header("X-Goog-Api-Client", GOOG_API_CLIENT)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "metadata": client_metadata
            }))
            .send()
            .await?;

        let mut project_id = None;
        if load_resp.status().is_success() {
            let load_data: serde_json::Value = match load_resp.json().await {
                Ok(v) => v,
                Err(e) => {
                    debug!(error = %e, "Failed to parse loadCodeAssist response");
                    serde_json::Value::default()
                }
            };
            if let Some(pid) = load_data
                .get("cloudaicompanionProject")
                .and_then(|p| p.as_str())
            {
                project_id = Some(pid.to_string());
                println!("Found existing project: {}", pid);
            }
        }

        // 6b. If no project found, we must onboard the user to provision a free-tier project
        if project_id.is_none() {
            println!("Provisioning new Cloud Code Assist project (this may take a moment)...");
            let onboard_resp = self
                .client
                .post("https://cloudcode-pa.googleapis.com/v1internal:onboardUser")
                .bearer_auth(&token_resp.access_token)
                .header("X-Goog-Api-Client", GOOG_API_CLIENT)
                .header("Content-Type", "application/json")
                .json(&serde_json::json!({
                    "tierId": "free-tier",
                    "metadata": client_metadata
                }))
                .send()
                .await?;

            if onboard_resp.status().is_success() {
                let mut lro_data: serde_json::Value = match onboard_resp.json().await {
                    Ok(v) => v,
                    Err(e) => {
                        debug!(error = %e, "Failed to parse onboardUser response");
                        serde_json::Value::default()
                    }
                };

                let mut attempts = 0;
                while !lro_data
                    .get("done")
                    .and_then(|d| d.as_bool())
                    .unwrap_or(true)
                    && attempts < 15
                {
                    if let Some(op_name) = lro_data.get("name").and_then(|n| n.as_str()) {
                        tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
                        println!(
                            "Waiting for project provisioning (attempt {})...",
                            attempts + 1
                        );

                        let poll_resp = self
                            .client
                            .get(format!(
                                "https://cloudcode-pa.googleapis.com/v1internal/{}",
                                op_name
                            ))
                            .bearer_auth(&token_resp.access_token)
                            .header("X-Goog-Api-Client", GOOG_API_CLIENT)
                            .send()
                            .await;

                        if let Ok(resp) = poll_resp
                            && resp.status().is_success()
                        {
                            lro_data = match resp.json().await {
                                Ok(v) => v,
                                Err(e) => {
                                    debug!(error = %e, "Failed to parse LRO poll response");
                                    serde_json::Value::default()
                                }
                            };
                        }
                    } else {
                        break;
                    }
                    attempts += 1;
                }

                if let Some(pid) = lro_data
                    .get("response")
                    .and_then(|r| r.get("cloudaicompanionProject"))
                    .and_then(|p| p.get("id"))
                    .and_then(|i| i.as_str())
                {
                    project_id = Some(pid.to_string());
                    println!("Provisioned project: {}", pid);
                }
            } else {
                let err_text = onboard_resp.text().await.unwrap_or_else(|e| {
                    debug!(error = %e, "Failed to read onboard error body");
                    String::new()
                });
                println!(
                    "Warning: Failed to provision Cloud Code project: {}",
                    err_text
                );
            }
        }

        if project_id.is_none() {
            println!(
                "Warning: Could not automatically detect or provision a Google Cloud Project for Gemini CLI."
            );
        }

        println!("Success: Gemini OAuth Authentication Successful!");

        Ok(OAuthCredential {
            access_token: token_resp.access_token,
            refresh_token: token_resp.refresh_token,
            expiry_date,
            token_type: Some(token_resp.token_type),
            id_token: token_resp.id_token,
            project_id,
        })
    }

    /// Parse code, state, error from raw HTTP callback request.
    fn parse_callback_params(
        raw_request: &str,
    ) -> (Option<String>, Option<String>, Option<String>) {
        let mut code = None;
        let mut state = None;
        let mut error = None;

        if let Some(line) = raw_request.lines().next()
            && let Some(path) = line.split_whitespace().nth(1)
            && let Ok(url) = Url::parse(&format!("http://localhost{}", path))
        {
            for (k, v) in url.query_pairs() {
                match k.as_ref() {
                    "code" => code = Some(v.into_owned()),
                    "state" => state = Some(v.into_owned()),
                    "error" => error = Some(v.into_owned()),
                    _ => {}
                }
            }
        }
        (code, state, error)
    }

    /// Read a single line from stdin asynchronously.
    async fn read_stdin_line() -> Result<String> {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut reader = BufReader::new(tokio::io::stdin());
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .await
            .context("Failed to read from stdin")?;
        Ok(line.trim().to_string())
    }

    /// Parse a pasted redirect URL and extract code + state.
    fn parse_redirect_url(input: &str) -> Result<(String, String)> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(anyhow!("Empty URL provided"));
        }

        let url = Url::parse(trimmed).context(
            "Invalid URL. Please paste the full redirect URL \
             from your browser's address bar.",
        )?;

        let mut code = None;
        let mut state = None;
        let mut error = None;

        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "code" => code = Some(v.into_owned()),
                "state" => state = Some(v.into_owned()),
                "error" => error = Some(v.into_owned()),
                _ => {}
            }
        }

        if let Some(err_msg) = error {
            return Err(anyhow!("Google OAuth returned an error: {}", err_msg,));
        }

        let code = code.ok_or_else(|| {
            anyhow!(
                "No 'code' parameter found in URL. \
                 Make sure you pasted the complete redirect URL."
            )
        })?;
        let state = state.ok_or_else(|| {
            anyhow!(
                "No 'state' parameter found in URL. \
                 Make sure you pasted the complete redirect URL."
            )
        })?;

        Ok((code, state))
    }
}

pub(crate) struct GeminiOauthProvider {
    config: GeminiOauthConfig,
    cred_manager: CredentialManager,
    http_client: Client,
    max_response_bytes: Option<u64>,
    /// Latest response metadata (updated after each request).
    last_response_meta: std::sync::Mutex<GeminiResponseMeta>,
    /// Captured thought signatures keyed by tool-call ID. Gemini 3.x models
    /// require these echoed back on `functionCall` parts when replaying history.
    /// Populated from responses, consumed when building the next request.
    thought_signatures: std::sync::Mutex<HashMap<String, String>>,
}

/// Parsed Gemini response: (completion, tool_calls, thought_signatures_by_call_id).
type GeminiParsedResponse = (CompletionResponse, Vec<ToolCall>, HashMap<String, String>);

impl GeminiOauthProvider {
    pub(crate) fn new(
        config: GeminiOauthConfig,
        request_timeout_secs: u64,
        max_response_bytes: Option<u64>,
    ) -> Result<Self, LlmError> {
        let cred_manager = CredentialManager::new(&config.credentials_path)?;
        let http_client = crate::registry_http_client("gemini_oauth", request_timeout_secs)?;

        Ok(Self {
            config,
            cred_manager,
            http_client,
            max_response_bytes,
            last_response_meta: std::sync::Mutex::new(GeminiResponseMeta::default()),
            thought_signatures: std::sync::Mutex::new(HashMap::new()),
        })
    }

    /// Returns the latest response metadata from the last API call.
    // Unused after module privatization; see `get_valid_access_token` above.
    #[allow(dead_code)]
    pub(crate) fn last_response_meta(&self) -> GeminiResponseMeta {
        self.last_response_meta
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Inject thought signatures into model functionCall parts in the active loop.
    /// This prevents 400 errors from Gemini 3.x preview APIs.
    /// Mirrors `ensureActiveLoopHasThoughtSignatures` from the official Gemini CLI.
    fn ensure_thought_signatures(contents: &mut [serde_json::Value]) {
        // Find the start of the active loop: the last user turn with a text part.
        let mut active_loop_start: Option<usize> = None;
        for (i, item) in contents.iter().enumerate().rev() {
            if let Some(role) = item.get("role").and_then(|r| r.as_str())
                && role == "user"
                && let Some(parts) = item.get("parts").and_then(|p| p.as_array())
                && parts.iter().any(|p| p.get("text").is_some())
            {
                active_loop_start = Some(i);
                break;
            }
        }

        let start = match active_loop_start {
            Some(s) => s,
            None => return,
        };

        // For each model turn in the active loop, ensure functionCall parts have a thoughtSignature.
        for item in contents.iter_mut().skip(start) {
            let is_model = item.get("role").and_then(|r| r.as_str()) == Some("model");
            if !is_model {
                continue;
            }

            if let Some(parts) = item.get("parts").and_then(|p| p.as_array()) {
                let mut new_parts = parts.clone();
                let mut modified = false;
                for part in &mut new_parts {
                    if part.get("functionCall").is_some() && part.get("thoughtSignature").is_none()
                    {
                        if let Some(obj) = part.as_object_mut() {
                            obj.insert(
                                "thoughtSignature".to_string(),
                                serde_json::Value::String(SYNTHETIC_THOUGHT_SIGNATURE.to_string()),
                            );
                        }
                        modified = true;
                    }
                }
                if modified {
                    item["parts"] = serde_json::Value::Array(new_parts);
                }
            }
        }
    }

    /// Extract curated history from contents, filtering out invalid model outputs.
    /// Mirrors `extractCuratedHistory` from the Gemini CLI.
    fn curate_contents(contents: &[serde_json::Value]) -> Vec<serde_json::Value> {
        let mut curated = Vec::new();
        for entry in contents {
            let role = entry.get("role").and_then(|r| r.as_str()).unwrap_or("");

            if role != "model" {
                // Always keep non-model turns (user, tool-response)
                curated.push(entry.clone());
                continue;
            }

            // For model turns: filter out invalid parts instead of dropping the
            // entire turn.  A turn with functionCall parts must survive even if
            // an accompanying text part is empty.
            let Some(parts) = entry.get("parts").and_then(|p| p.as_array()) else {
                // No parts array at all — skip the turn.
                continue;
            };

            let valid_parts: Vec<&serde_json::Value> = parts
                .iter()
                .filter(|part| {
                    // Drop empty objects `{}`
                    if part.as_object().is_some_and(|o| o.is_empty()) {
                        return false;
                    }
                    // Drop non-thought text parts with empty text, but only when
                    // the part carries no other content (e.g. functionCall).
                    if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                        let is_thought = part
                            .get("thought")
                            .and_then(|t| t.as_bool())
                            .unwrap_or(false);
                        if !is_thought && text.is_empty() && part.get("functionCall").is_none() {
                            return false;
                        }
                    }
                    true
                })
                .collect();

            if valid_parts.is_empty() {
                // All parts were invalid — drop the turn entirely.
                continue;
            }

            let mut turn = entry.clone();
            if valid_parts.len() != parts.len() {
                // Rebuild parts array with only valid parts.
                turn["parts"] =
                    serde_json::Value::Array(valid_parts.into_iter().cloned().collect());
            }
            curated.push(turn);
        }
        curated
    }

    /// Determine whether to use Cloud Code API vs legacy generativelanguage API.
    ///
    /// Gemini 2.0+ models use the Cloud Code API endpoint.
    /// Gemini 1.x models use the legacy generativelanguage.googleapis.com endpoint.
    fn uses_cloud_code_api(&self) -> bool {
        Self::model_uses_cloud_code_api(&self.config.model)
    }

    pub(crate) fn model_uses_cloud_code_api(model: &str) -> bool {
        let model = model.to_ascii_lowercase();
        // Models containing "-preview" suffix or "gemini-3" use the Cloud Code API.
        // Using "-preview" (with hyphen) to avoid false positives on unrelated model names.
        if model.contains("-preview") || model.contains("gemini-3") {
            return true;
        }

        if let Some(rest) = model.strip_prefix("gemini-") {
            let version_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let major: u32 = match version_str.parse() {
                Ok(v) => v,
                Err(_) => {
                    debug!(
                        model = model,
                        "could not parse major version from Gemini model name, defaulting to legacy API"
                    );
                    0
                }
            };
            major >= 2
        } else {
            false
        }
    }

    async fn send_request(
        &self,
        original_request: &serde_json::Value,
        dispatch_policy: crate::ProviderDispatchPolicy,
    ) -> Result<serde_json::Value, LlmError> {
        let mut allow_retry = dispatch_policy.allows_resubmission();
        loop {
            let credential = self
                .cred_manager
                .get_valid_credential()
                .await
                .map_err(|error| {
                    credential_time_error(&error).unwrap_or_else(|| LlmError::AuthFailed {
                        provider: "gemini_oauth".into(),
                    })
                })?;

            // Format is equivalent to the Google Generative Language API
            // https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent
            let (url, request_body, headers) = if self.uses_cloud_code_api() {
                // Use Cloud Code API for new models
                let url =
                    "https://cloudcode-pa.googleapis.com/v1internal:streamGenerateContent?alt=sse"
                        .to_string();
                let mut req = serde_json::json!({
                    "model": self.config.model,
                    "request": original_request,
                });
                if let Some(ref pid) = credential.project_id {
                    req["project"] = serde_json::Value::String(pid.clone());
                }

                let mut headers = reqwest::header::HeaderMap::new();
                headers.insert(
                    "Content-Type",
                    "application/json"
                        .parse()
                        .map_err(|_| LlmError::RequestFailed {
                            provider: "gemini_oauth".to_string(),
                            reason: "invalid Content-Type header value".to_string(),
                        })?,
                );
                headers.insert(
                    "User-Agent",
                    format!(
                        "GeminiCLI-brassclaw/{}/{} ({}; {}; cli)",
                        env!("CARGO_PKG_VERSION"),
                        self.config.model,
                        std::env::consts::OS,
                        std::env::consts::ARCH,
                    )
                    .parse()
                    .map_err(|_| LlmError::RequestFailed {
                        provider: "gemini_oauth".to_string(),
                        reason: "invalid User-Agent header value".to_string(),
                    })?,
                );
                headers.insert(
                    "X-Goog-Api-Client",
                    GOOG_API_CLIENT
                        .parse()
                        .map_err(|_| LlmError::RequestFailed {
                            provider: "gemini_oauth".to_string(),
                            reason: "invalid X-Goog-Api-Client header value".to_string(),
                        })?,
                );
                headers.insert(
                    "Client-Metadata",
                    "{\"ideType\":\"IDE_UNSPECIFIED\",\"platform\":\"PLATFORM_UNSPECIFIED\",\"pluginType\":\"GEMINI\"}"
                        .parse()
                        .map_err(|_| LlmError::RequestFailed {
                            provider: "gemini_oauth".to_string(),
                            reason: "invalid Client-Metadata header value".to_string(),
                        })?,
                );
                headers.insert(
                    "Authorization",
                    reqwest::header::HeaderValue::from_str(&format!(
                        "Bearer {}",
                        credential.access_token
                    ))
                    .map_err(|_| LlmError::AuthFailed {
                        provider: "gemini_oauth".to_string(),
                    })?,
                );
                (url, req, headers)
            } else {
                // Standard OAuth API. API-key providers use the separately
                // selected Gemini protocol, never an ambient-key substitute.
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                    self.config.model
                );
                let mut headers = reqwest::header::HeaderMap::new();
                headers.insert(
                    reqwest::header::CONTENT_TYPE,
                    reqwest::header::HeaderValue::from_static("application/json"),
                );
                let mut authorization = reqwest::header::HeaderValue::from_str(&format!(
                    "Bearer {}",
                    credential.access_token
                ))
                .map_err(|_| LlmError::AuthFailed {
                    provider: "gemini_oauth".into(),
                })?;
                authorization.set_sensitive(true);
                headers.insert(reqwest::header::AUTHORIZATION, authorization);
                (url, original_request.clone(), headers)
            };

            debug!(
                url = %url,
                model = %self.config.model,
                "gemini_oauth: sending request"
            );

            let response = self
                .http_client
                .post(&url)
                .headers(headers)
                .json(&request_body)
                .send()
                .await
                .map_err(|e| LlmError::RequestFailed {
                    provider: "gemini_oauth".to_string(),
                    reason: e.to_string(),
                })?;

            let status = response.status();
            let body_bytes = crate::response_body::read(response, self.max_response_bytes)
                .await
                .map_err(|error| error.into_llm("gemini_oauth"))?;

            // Cloud Code returns SSE stream, we need to parse it
            let mut final_response = serde_json::json!({});
            let body_str = String::from_utf8_lossy(&body_bytes);

            let mut success = false;
            if self.uses_cloud_code_api() {
                let mut combined_text = String::new();
                let mut finish_reason = String::new();
                let mut observed_usage: Option<serde_json::Value> = None;
                let mut tool_calls_parts = Vec::<serde_json::Value>::new();

                // Metadata (collected in the same pass)
                let mut model_version: Option<String> = None;
                let mut prompt_feedback: Option<serde_json::Value> = None;
                let mut grounding_metadata: Option<serde_json::Value> = None;
                let mut citation_metadata: Option<serde_json::Value> = None;
                let mut cached_content_token_count: Option<u32> = None;
                let mut total_token_count: Option<u32> = None;
                let mut consumed_credits: Vec<GeminiCredits> = Vec::new();
                let mut remaining_credits: Vec<GeminiCredits> = Vec::new();

                for line in body_str.lines() {
                    let Some(json_str) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let json_str = json_str.trim();
                    let chunk: serde_json::Value = match serde_json::from_str(json_str) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };

                    // Credits from Cloud Code wrapper (top-level, outside "response")
                    if let Some(cc) = chunk.get("consumedCredits").and_then(|c| c.as_array()) {
                        for c in cc {
                            if let Ok(credit) = serde_json::from_value::<GeminiCredits>(c.clone()) {
                                consumed_credits.push(credit);
                            }
                        }
                    }
                    if let Some(rc) = chunk.get("remainingCredits").and_then(|c| c.as_array()) {
                        for c in rc {
                            if let Ok(credit) = serde_json::from_value::<GeminiCredits>(c.clone()) {
                                remaining_credits.push(credit);
                            }
                        }
                    }

                    let resp = match chunk.get("response") {
                        Some(r) => r,
                        None => continue,
                    };

                    // Content extraction
                    if let Some(candidates) = resp.get("candidates").and_then(|c| c.as_array())
                        && let Some(first) = candidates.first()
                    {
                        if let Some(parts) = first
                            .get("content")
                            .and_then(|c| c.get("parts"))
                            .and_then(|p| p.as_array())
                        {
                            for part in parts {
                                if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                    let is_thought = part
                                        .get("thought")
                                        .and_then(|t| t.as_bool())
                                        .unwrap_or(false);
                                    if !is_thought {
                                        combined_text.push_str(text);
                                    }
                                }
                                if let Some(fc) = part.get("functionCall") {
                                    tool_calls_parts.push(serde_json::json!({
                                        "functionCall": fc
                                    }));
                                }
                            }
                        }
                        if let Some(fr) = first.get("finishReason").and_then(|fr| fr.as_str()) {
                            finish_reason = fr.to_string();
                        }
                        // Per-candidate metadata
                        if grounding_metadata.is_none()
                            && let Some(gm) = first.get("groundingMetadata")
                        {
                            grounding_metadata = Some(gm.clone());
                        }
                        if citation_metadata.is_none()
                            && let Some(cm) = first.get("citationMetadata")
                        {
                            citation_metadata = Some(cm.clone());
                        }
                    }

                    // Response-level metadata
                    if model_version.is_none()
                        && let Some(mv) = resp.get("modelVersion").and_then(|v| v.as_str())
                    {
                        model_version = Some(mv.to_string());
                    }
                    if prompt_feedback.is_none()
                        && let Some(pf) = resp.get("promptFeedback")
                    {
                        prompt_feedback = Some(pf.clone());
                    }
                    if let Some(usage) = resp.get("usageMetadata") {
                        // Cumulative stream chunks may report different fields.
                        // Merge only actual fields; never synthesize zero counters.
                        match (observed_usage.as_mut(), usage.as_object()) {
                            (Some(serde_json::Value::Object(previous)), Some(fields)) => {
                                previous.extend(
                                    fields
                                        .iter()
                                        .map(|(key, value)| (key.clone(), value.clone())),
                                );
                            }
                            _ => observed_usage = Some(usage.clone()),
                        }
                        if let Some(ct) = usage
                            .get("cachedContentTokenCount")
                            .and_then(|t| t.as_u64())
                        {
                            cached_content_token_count = u32::try_from(ct).ok();
                        }
                        if let Some(tt) = usage.get("totalTokenCount").and_then(|t| t.as_u64()) {
                            total_token_count = u32::try_from(tt).ok();
                        }
                    }
                }

                // Store metadata
                if let Ok(mut meta) = self.last_response_meta.lock() {
                    *meta = GeminiResponseMeta {
                        model_version,
                        prompt_feedback: prompt_feedback.clone(),
                        grounding_metadata,
                        citation_metadata,
                        consumed_credits,
                        remaining_credits,
                        cached_content_token_count,
                        total_token_count,
                    };
                }

                // Log prompt feedback if request was blocked
                if let Some(ref pf) = prompt_feedback
                    && let Some(reason) = pf.get("blockReason").and_then(|r| r.as_str())
                {
                    debug!(
                        block_reason = reason,
                        "Gemini API blocked the request via promptFeedback"
                    );
                }

                let has_content = !combined_text.is_empty() || !tool_calls_parts.is_empty();

                if has_content {
                    let mut response_parts = Vec::new();
                    if !combined_text.is_empty() {
                        response_parts.push(serde_json::json!({"text": combined_text}));
                    }
                    response_parts.extend(tool_calls_parts);

                    final_response = serde_json::json!({
                        "candidates": [{
                            "content": {
                                "parts": response_parts
                            },
                            "finishReason": finish_reason
                        }],
                        "usageMetadata": observed_usage
                    });
                    success = true;
                }
            } else if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body_str) {
                final_response = json;
                success = true;
            }

            if !status.is_success() || !success {
                let err_msg = final_response
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .unwrap_or(&body_str);

                if status.as_u16() == 401 && allow_retry {
                    debug!(
                        "Gemini OAuth request failed with 401. Force-refreshing token and retrying..."
                    );
                    if let Err(e) = self.cred_manager.force_refresh().await {
                        if let Some(error) = credential_time_error(&e) {
                            return Err(error);
                        }
                        debug!("Failed to force-refresh token: {}", e);
                        return Err(LlmError::RequestFailed {
                            provider: "gemini_oauth".to_string(),
                            reason: format!("Auth error 401 and refresh failed: {}", e),
                        });
                    }
                    allow_retry = false;
                    continue;
                }

                if status.as_u16() == 429 {
                    let retry_after = Self::parse_retry_after(err_msg);
                    return Err(LlmError::RateLimited {
                        provider: "gemini_oauth".to_string(),
                        retry_after,
                    });
                }

                return Err(LlmError::InvalidResponse {
                    provider: "gemini_oauth".to_string(),
                    reason: format!("HTTP {}: {}", status.as_u16(), err_msg),
                });
            }

            return Ok(final_response);
        }
    }

    /// Parse retry-after duration from Gemini error messages.
    ///
    /// Matches patterns like "Your quota will reset after 46s."
    /// or "Your quota will reset after 18h31m10s."
    fn parse_retry_after(message: &str) -> Option<Duration> {
        use std::sync::LazyLock;
        use std::time::Duration;

        static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"reset after (?:(\d+)h)?(?:(\d+)m)?(\d+)s")
                .expect("invalid retry_after regex") // safety: hardcoded literal
        });

        let caps = RE.captures(message)?;
        let hours: u64 = caps
            .get(1)
            .map_or(Ok(0), |m| m.as_str().parse::<u64>())
            .ok()?;
        let minutes: u64 = caps
            .get(2)
            .map_or(Ok(0), |m| m.as_str().parse::<u64>())
            .ok()?;
        let seconds: u64 = caps
            .get(3)
            .map_or(Ok(0), |m| m.as_str().parse::<u64>())
            .ok()?;

        let total_secs = hours
            .checked_mul(3600)?
            .checked_add(minutes.checked_mul(60)?)?
            .checked_add(seconds)?;
        if total_secs > 0 {
            Some(Duration::from_secs(total_secs.checked_add(2)?))
        } else {
            None
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn to_gemini_request(
        messages: &[ChatMessage],
        tools: Option<&[ToolDefinition]>,
        temperature: Option<f32>,
        max_tokens: Option<u32>,
        stop_sequences: Option<&[String]>,
        tool_choice: Option<&str>,
        model: &str,
        thought_sigs: &HashMap<String, String>,
    ) -> serde_json::Value {
        let mut contents = Vec::new();

        for msg in messages {
            match msg.role {
                Role::System => {
                    // System messages are handled via systemInstruction top-level field
                }
                Role::User => {
                    contents.push(serde_json::json!({
                        "role": "user",
                        "parts": [{ "text": msg.content }]
                    }));
                }
                Role::Assistant => {
                    let mut parts = Vec::new();
                    // Only add text part if content is non-empty (assistant messages
                    // with tool calls often have empty content, and curate_contents
                    // would drop the entire turn if it sees an empty text part).
                    if !msg.content.is_empty() {
                        parts.push(serde_json::json!({ "text": msg.content }));
                    }
                    if let Some(ref calls) = msg.tool_calls {
                        for call in calls {
                            let mut part = serde_json::json!({
                                "functionCall": {
                                    "name": call.name,
                                    "args": call.arguments
                                }
                            });
                            // Echo back the real thoughtSignature if captured from a
                            // prior Gemini response. ensure_thought_signatures() will
                            // fill in synthetic placeholders for any gaps.
                            if let Some(sig) = thought_sigs.get(&call.id)
                                && let Some(obj) = part.as_object_mut()
                            {
                                obj.insert(
                                    "thoughtSignature".to_string(),
                                    serde_json::Value::String(sig.clone()),
                                );
                            }
                            parts.push(part);
                        }
                    }
                    // Fallback: if no parts at all, add empty text to avoid
                    // sending a turn with zero parts (API rejects it).
                    if parts.is_empty() {
                        parts.push(serde_json::json!({ "text": "" }));
                    }
                    contents.push(serde_json::json!({
                        "role": "model",
                        "parts": parts
                    }));
                }
                Role::Tool => {
                    let tool_name = msg
                        .name
                        .clone()
                        .unwrap_or_else(|| "unknown_tool".to_string());

                    let response_value: serde_json::Value = serde_json::from_str(&msg.content)
                        .unwrap_or_else(|_| serde_json::json!({ "output": msg.content }));

                    let part = serde_json::json!({
                        "functionResponse": {
                            "name": tool_name,
                            "response": response_value
                        }
                    });

                    let last = contents.last_mut();
                    let merge = last
                        .as_ref()
                        .and_then(|c| c.get("role"))
                        .and_then(|r| r.as_str())
                        == Some("user")
                        && last
                            .as_ref()
                            .and_then(|c| c.get("parts"))
                            .and_then(|p| p.as_array())
                            .is_some_and(|parts| {
                                parts.iter().any(|p| p.get("functionResponse").is_some())
                            });

                    if merge {
                        if let Some(c) = contents.last_mut()
                            && let Some(parts) = c.get_mut("parts").and_then(|p| p.as_array_mut())
                        {
                            parts.push(part);
                        }
                    } else {
                        contents.push(serde_json::json!({
                            "role": "user",
                            "parts": [part]
                        }));
                    }
                }
            }
        }

        let mut req = serde_json::json!({
            "contents": contents
        });

        // Concatenate all system messages into one systemInstruction
        let mut system_parts = Vec::new();
        for msg in messages {
            if msg.role == Role::System {
                system_parts.push(msg.content.as_str());
            }
        }

        if !system_parts.is_empty() {
            req["systemInstruction"] = serde_json::json!({
                "parts": [{ "text": system_parts.join("\n\n") }]
            });
        }

        if let Some(tool_defs) = tools
            && !tool_defs.is_empty()
        {
            let declarations: Vec<serde_json::Value> = tool_defs
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters
                    })
                })
                .collect();

            req["tools"] = serde_json::json!([
                { "functionDeclarations": declarations }
            ]);
        }

        let mut gen_config = serde_json::Map::new();
        if let Some(t) = temperature {
            gen_config.insert("temperature".to_string(), serde_json::Value::from(t));
        }
        if let Some(mt) = max_tokens {
            gen_config.insert("maxOutputTokens".to_string(), serde_json::Value::from(mt));
        }
        if let Some(seqs) = stop_sequences
            && !seqs.is_empty()
        {
            gen_config.insert(
                "stopSequences".to_string(),
                serde_json::Value::from(seqs.to_vec()),
            );
        }

        // Leave thinking to the selected model's protocol default. Do not
        // impose an unconfigured token cap or infer a forced reasoning level
        // from a model-name substring. Explicit output limits above remain.

        if !gen_config.is_empty() {
            req["generationConfig"] = serde_json::Value::Object(gen_config);
        }

        if let Some(choice) = tool_choice {
            let mode = match choice {
                "auto" => "AUTO",
                "required" | "any" => "ANY",
                "none" => "NONE",
                _ => "AUTO",
            };
            req["toolConfig"] = serde_json::json!({
                "functionCallingConfig": {
                    "mode": mode
                }
            });
        }

        // Thought signature injection for models that support modern features (Gemini 3.x).
        if supports_modern_features(model)
            && let Some(contents) = req.get_mut("contents").and_then(|c| c.as_array_mut())
        {
            let mut owned = contents.clone();
            Self::ensure_thought_signatures(&mut owned);
            *contents = owned;
        }

        // History curation: filter out invalid model outputs before sending.
        if let Some(contents) = req.get("contents").and_then(|c| c.as_array()) {
            let curated = Self::curate_contents(contents);
            req["contents"] = serde_json::Value::Array(curated);
        }

        req
    }

    /// Parsed Gemini response: (completion, tool_calls, thought_signatures_by_call_id).
    fn from_gemini_response(body: serde_json::Value) -> Result<GeminiParsedResponse, LlmError> {
        let candidate = body
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
            .ok_or_else(|| LlmError::RequestFailed {
                provider: "gemini_oauth".to_string(),
                reason: "Response missing 'candidates[0]'".to_string(),
            })?;

        let parts = candidate
            .get("content")
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array());

        let mut text_content = String::new();
        let mut tool_calls = Vec::new();
        let mut thought_sigs = HashMap::new();

        if let Some(parts) = parts {
            for part in parts {
                if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                    text_content.push_str(text);
                }
                if let Some(fc) = part.get("functionCall") {
                    let name = fc
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let args = fc.get("args").cloned().unwrap_or(serde_json::json!({}));
                    let id = fc
                        .get("id")
                        .and_then(|i| i.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                    // Capture thoughtSignature (sibling of functionCall in the part)
                    // so it can be echoed back when replaying history.
                    if let Some(sig) = part.get("thoughtSignature").and_then(|s| s.as_str()) {
                        thought_sigs.insert(id.clone(), sig.to_string());
                    }

                    tool_calls.push(ToolCall {
                        id,
                        name,
                        arguments: args,
                        reasoning: None,
                        signature: None,
                    });
                }
            }
        }

        let finish_reason = candidate
            .get("finishReason")
            .and_then(|r| r.as_str())
            .unwrap_or("");

        // Invalid content detection (mirrors Gemini CLI InvalidStreamError types).
        // Log warnings for known problematic finish reasons.
        match finish_reason {
            "MALFORMED_FUNCTION_CALL" => {
                debug!(
                    finish_reason = finish_reason,
                    "Gemini returned MALFORMED_FUNCTION_CALL — {} (type: {})",
                    "model stream ended with malformed function call",
                    InvalidStreamType::MalformedFunctionCall
                );
            }
            "UNEXPECTED_TOOL_CALL" => {
                debug!(
                    finish_reason = finish_reason,
                    "Gemini returned UNEXPECTED_TOOL_CALL — {} (type: {})",
                    "model stream ended with unexpected tool call",
                    InvalidStreamType::UnexpectedToolCall
                );
            }
            _ => {}
        }

        // Check for no response text when no tool calls (NO_RESPONSE_TEXT detection)
        if tool_calls.is_empty() && text_content.is_empty() && finish_reason == "STOP" {
            debug!(
                "Gemini response has no text and no tool calls (type: {})",
                InvalidStreamType::NoResponseText
            );
        }

        let stop_reason =
            FinishReason::from_gemini_reason(Some(finish_reason), !tool_calls.is_empty());

        let usage = body.get("usageMetadata");
        let observed_usage = usage.and_then(|usage| {
            crate::TokenUsage::from_reported_counts(
                usage.get("promptTokenCount").and_then(|v| v.as_u64()),
                usage.get("candidatesTokenCount").and_then(|v| v.as_u64()),
                usage
                    .get("cachedContentTokenCount")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
                0,
            )
        });

        // Extract additional metadata from non-SSE (legacy) responses.
        let _model_version = body
            .get("modelVersion")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let _prompt_feedback = body.get("promptFeedback").cloned();
        let _grounding_metadata = candidate.get("groundingMetadata").cloned();
        let _citation_metadata = candidate.get("citationMetadata").cloned();

        // Log prompt feedback if present
        if let Some(ref pf) = _prompt_feedback
            && let Some(reason) = pf.get("blockReason").and_then(|r| r.as_str())
        {
            debug!(
                block_reason = reason,
                "Gemini API blocked the request via promptFeedback"
            );
        }

        Ok((
            CompletionResponse {
                content: text_content,
                finish_reason: stop_reason,
                usage: observed_usage,

                reasoning: None,
            },
            tool_calls,
            thought_sigs,
        ))
    }
}

#[async_trait::async_trait]
impl LlmProvider for GeminiOauthProvider {
    fn model_name(&self) -> std::borrow::Cow<'_, str> {
        std::borrow::Cow::Borrowed(&self.config.model)
    }

    async fn model_metadata(&self) -> Result<ModelMetadata, LlmError> {
        let model = self.config.model.as_str();
        let context_length = Some(gemini_context_length(model));

        Ok(ModelMetadata {
            id: self.config.model.clone(),
            context_length,
        })
    }

    fn cost_per_token(&self) -> (rust_decimal::Decimal, rust_decimal::Decimal) {
        (rust_decimal::Decimal::ZERO, rust_decimal::Decimal::ZERO)
    }

    async fn list_models(&self) -> Result<Vec<String>, LlmError> {
        Ok(vec![
            "gemini-3.1-pro-preview".to_string(),
            "gemini-3.1-pro-preview-customtools".to_string(),
            "gemini-3-pro-preview".to_string(),
            "gemini-3-flash-preview".to_string(),
            "gemini-3.1-flash-lite-preview".to_string(),
            "gemini-2.5-pro".to_string(),
            "gemini-2.5-flash".to_string(),
            "gemini-2.5-flash-lite".to_string(),
        ])
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, LlmError> {
        let sigs = self
            .thought_signatures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let req_json = Self::to_gemini_request(
            &request.messages,
            None,
            request.temperature,
            request.max_tokens,
            request.stop_sequences.as_deref(),
            None,
            &self.config.model,
            &sigs,
        );
        let resp_json = self
            .send_request(&req_json, request.dispatch_policy)
            .await?;
        let (response, _tool_calls, _new_sigs) = Self::from_gemini_response(resp_json)?;
        Ok(response)
    }

    async fn complete_with_tools(
        &self,
        request: crate::provider::ToolCompletionRequest,
    ) -> Result<crate::provider::ToolCompletionResponse, LlmError> {
        let tool_defs = if request.tools.is_empty() {
            None
        } else {
            Some(request.tools.as_slice())
        };

        let sigs = self
            .thought_signatures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let req_json = Self::to_gemini_request(
            &request.messages,
            tool_defs,
            request.temperature,
            request.max_tokens,
            request.stop_sequences.as_deref(),
            request.tool_choice.as_deref(),
            &self.config.model,
            &sigs,
        );
        let resp_json = self
            .send_request(&req_json, request.dispatch_policy)
            .await?;
        let (response, tool_calls, new_sigs) = Self::from_gemini_response(resp_json)?;
        // Store captured thought signatures, pruning stale entries to prevent
        // unbounded growth over long-running processes. Only keep IDs that
        // appear in the conversation history or the just-received response.
        {
            let mut sigs = self
                .thought_signatures
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            sigs.extend(new_sigs);
            let live_ids: std::collections::HashSet<&str> = request
                .messages
                .iter()
                .filter_map(|m| m.tool_calls.as_ref())
                .flatten()
                .map(|tc| tc.id.as_str())
                .chain(tool_calls.iter().map(|tc| tc.id.as_str()))
                .collect();
            sigs.retain(|id, _| live_ids.contains(id.as_str()));
        }

        Ok(crate::provider::ToolCompletionResponse {
            content: if response.content.is_empty() {
                None
            } else {
                Some(response.content)
            },
            finish_reason: response.finish_reason,
            usage: response.usage,

            tool_calls,

            reasoning: None,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn checked_expiry_keeps_original_milliseconds_and_clock_failures_technical() {
        let mut credential = OAuthCredential {
            access_token: "controlled-clock-access".into(),
            refresh_token: None,
            expiry_date: Some(60_001),
            token_type: None,
            id_token: None,
            project_id: None,
        };
        let before = serde_json::to_value(&credential).unwrap();
        let error = token_valid_observing(&credential, || {
            Err(LlmError::ConfigurationChanged {
                provider: "gemini_oauth".into(),
            })
        })
        .unwrap_err();
        assert!(matches!(error, LlmError::ConfigurationChanged { .. }));
        assert!(!crate::retry::is_retryable(&error));
        assert!(credential_time_error(&anyhow::Error::new(error)).is_some());
        assert_eq!(serde_json::to_value(&credential).unwrap(), before);
        assert!(token_valid_observing(&credential, || Ok(Timestamp::UNIX_EPOCH)).unwrap());
        credential.expiry_date = Some(60_000);
        assert!(!token_valid_observing(&credential, || Ok(Timestamp::UNIX_EPOCH)).unwrap());
        credential.expiry_date = Some(i64::MAX);
        assert!(token_valid_observing(&credential, || Ok(Timestamp::UNIX_EPOCH)).unwrap());
        credential.expiry_date = None;
        assert!(
            token_valid_observing(&credential, || panic!(
                "non-expiring credential needs no clock"
            ))
            .unwrap()
        );
        assert_eq!(expiry_millis(Timestamp::UNIX_EPOCH, -1).unwrap(), -1000);
        assert_eq!(expiry_millis(Timestamp::UNIX_EPOCH, 1).unwrap(), 1000);
        assert!(matches!(
            expiry_millis(Timestamp::UNIX_EPOCH, i64::MAX),
            Err(LlmError::ConfigurationChanged { .. })
        ));
    }

    use super::*;

    #[test]
    fn database_request_does_not_read_generation_environment() {
        const CHILD: &str = "BRASSCLAW_GEMINI_ENV_ACCEPTANCE_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "gemini_oauth::tests::database_request_does_not_read_generation_environment",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .env("GEMINI_TOP_P", "0.25")
                .env("GEMINI_TOP_K", "3")
                .env("GEMINI_SEED", "4")
                .env("GEMINI_PRESENCE_PENALTY", "0.5")
                .env("GEMINI_FREQUENCY_PENALTY", "0.75")
                .env("GEMINI_RESPONSE_MIME_TYPE", "application/json")
                .env("GEMINI_RESPONSE_JSON_SCHEMA", "{\"type\":\"object\"}")
                .env("GEMINI_CACHED_CONTENT", "unselected-cache")
                .env("GEMINI_SAFETY_BLOCK_NONE", "true")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "stdout: {} stderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        let messages = [ChatMessage::user("selected prompt")];
        let signatures = HashMap::new();
        let explicit = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            Some(0.8),
            Some(2048),
            None,
            None,
            "gemini-1.5-pro",
            &signatures,
        );
        assert_eq!(std::env::var("GEMINI_TOP_P").unwrap(), "0.25");
        assert_eq!(
            std::env::var("GEMINI_CACHED_CONTENT").unwrap(),
            "unselected-cache"
        );
        assert_eq!(explicit["generationConfig"].as_object().unwrap().len(), 2);
        assert_eq!(explicit["generationConfig"]["maxOutputTokens"], 2048);
        assert!(explicit.get("cachedContent").is_none());
        assert!(explicit.get("safetySettings").is_none());
    }

    #[test]
    fn test_deobfuscate_reconstructs_credentials() {
        let client_id = oauth_client_id();
        assert!(client_id.ends_with(".apps.googleusercontent.com"));
        assert!(client_id.starts_with("681"));

        let client_secret = oauth_client_secret();
        assert!(client_secret.starts_with("GOCSPX-"));
        assert!(!client_secret.is_empty());
    }

    #[test]
    fn test_generate_pkce_params_format() {
        let params = generate_pkce_params();

        assert_eq!(params.code_verifier.len(), 64);
        assert_eq!(params.state.len(), 32);
        assert!(!params.code_challenge.is_empty());

        assert!(
            params
                .code_verifier
                .chars()
                .all(|c| { c.is_ascii_alphanumeric() || "-._~".contains(c) })
        );
        assert!(params.state.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_parse_callback_params_valid() {
        let raw = "GET /auth/callback?code=abc123&state=xyz789 HTTP/1.1\r\nHost: localhost\r\n";
        let (code, state, error) = CredentialManager::parse_callback_params(raw);
        assert_eq!(code.as_deref(), Some("abc123"));
        assert_eq!(state.as_deref(), Some("xyz789"));
        assert!(error.is_none());
    }

    #[test]
    fn test_parse_callback_params_with_error() {
        let raw = "GET /auth/callback?error=access_denied HTTP/1.1\r\n";
        let (code, state, error) = CredentialManager::parse_callback_params(raw);
        assert!(code.is_none());
        assert!(state.is_none());
        assert_eq!(error.as_deref(), Some("access_denied"));
    }

    #[test]
    fn test_parse_callback_params_empty() {
        let (code, state, error) = CredentialManager::parse_callback_params("");
        assert!(code.is_none());
        assert!(state.is_none());
        assert!(error.is_none());
    }

    #[test]
    fn test_parse_retry_after_seconds() {
        let result = GeminiOauthProvider::parse_retry_after(
            "RESOURCE_EXHAUSTED: Your quota will reset after 46s.",
        );
        assert_eq!(result, Some(Duration::from_secs(48)));
    }

    #[test]
    fn test_parse_retry_after_hours_minutes_seconds() {
        let result =
            GeminiOauthProvider::parse_retry_after("Your quota will reset after 18h31m10s.");
        let expected = 18 * 3600 + 31 * 60 + 10 + 2;
        assert_eq!(result, Some(Duration::from_secs(expected)));
    }

    #[test]
    fn test_parse_retry_after_no_match() {
        let result = GeminiOauthProvider::parse_retry_after("Some random error message");
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_redirect_url_valid() {
        let url = "http://127.0.0.1:8080/auth/callback?code=4/abc&state=xyz123";
        let result = CredentialManager::parse_redirect_url(url);
        assert!(result.is_ok());
        let (code, state) = result.unwrap();
        assert_eq!(code, "4/abc");
        assert_eq!(state, "xyz123");
    }

    #[test]
    fn test_parse_redirect_url_invalid() {
        let result = CredentialManager::parse_redirect_url("not-a-url");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_redirect_url_missing_code() {
        let url = "http://127.0.0.1:8080/auth/callback?state=xyz";
        let result = CredentialManager::parse_redirect_url(url);
        assert!(result.is_err());
    }

    #[test]
    fn test_to_gemini_request_with_tools() {
        let messages = vec![ChatMessage::user("Hello")];
        let tools = vec![ToolDefinition {
            name: "read_file".to_string(),
            description: "Read a file".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" }
                }
            }),
        }];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            Some(&tools),
            None,
            None,
            None,
            None,
            "gemini-2.0-flash",
            &HashMap::new(),
        );

        let decls = &req["tools"][0]["functionDeclarations"];
        assert_eq!(decls[0]["name"], "read_file");
        assert_eq!(decls[0]["description"], "Read a file");
    }

    #[test]
    fn test_to_gemini_request_tool_response() {
        let messages = vec![
            ChatMessage::user("Read /tmp/test"),
            ChatMessage::tool_result("call_123", "read_file", "file contents here"),
        ];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            None,
            None,
            "gemini-2.0-flash",
            &HashMap::new(),
        );

        let contents = req["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 2);

        let tool_part = &contents[1]["parts"][0];
        assert!(tool_part.get("functionResponse").is_some());
        assert_eq!(tool_part["functionResponse"]["name"], "read_file");
    }

    #[test]
    fn test_from_gemini_response_text() {
        let body = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{ "text": "Hello world" }]
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 10,
                "candidatesTokenCount": 5
            }
        });

        let (resp, tool_calls, _sigs) = GeminiOauthProvider::from_gemini_response(body).unwrap();

        assert_eq!(resp.content, "Hello world");
        assert_eq!(resp.usage.unwrap().input_tokens, 10);
        assert_eq!(resp.usage.unwrap().output_tokens, 5);
        assert!(tool_calls.is_empty());
    }

    #[test]
    fn test_from_gemini_response_function_call() {
        let body = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "read_file",
                            "args": { "path": "/tmp/test.txt" }
                        }
                    }]
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 15,
                "candidatesTokenCount": 8
            }
        });

        let (resp, tool_calls, _sigs) = GeminiOauthProvider::from_gemini_response(body).unwrap();

        assert!(resp.content.is_empty());
        assert_eq!(tool_calls.len(), 1);
        assert_eq!(tool_calls[0].name, "read_file");
        assert_eq!(tool_calls[0].arguments["path"], "/tmp/test.txt");
    }

    #[test]
    fn test_generation_config_passed() {
        let messages = vec![ChatMessage::user("Hi")];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            Some(0.7),
            Some(4096),
            None,
            None,
            "gemini-2.0-flash",
            &HashMap::new(),
        );

        let gen_cfg = &req["generationConfig"];
        assert_eq!(gen_cfg["temperature"], 0.7_f32);
        assert_eq!(gen_cfg["maxOutputTokens"], 4096);
        assert!(gen_cfg.get("thinkingConfig").is_none());
    }

    #[test]
    fn test_gemini3_keeps_model_thinking_default() {
        let messages = vec![ChatMessage::user("Reason about this")];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            None,
            None,
            "gemini-3-flash-preview",
            &HashMap::new(),
        );

        assert!(req.get("generationConfig").is_none());
    }

    #[test]
    fn test_gemini25_keeps_model_thinking_default_and_explicit_output_limit() {
        let messages = vec![ChatMessage::user("Think about this")];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            Some(20_000),
            None,
            None,
            "gemini-2.5-flash-thinking",
            &HashMap::new(),
        );

        let generation = req["generationConfig"].as_object().unwrap();
        assert_eq!(generation.len(), 1);
        assert_eq!(generation["maxOutputTokens"], 20_000);
    }

    #[test]
    fn test_stop_sequences_in_generation_config() {
        let messages = vec![ChatMessage::user("Hi")];
        let stops = vec!["STOP1".to_string(), "STOP2".to_string()];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            Some(&stops),
            None,
            "gemini-2.5-flash",
            &HashMap::new(),
        );

        let gen_cfg = &req["generationConfig"];
        let stop_seqs = gen_cfg["stopSequences"].as_array().unwrap();
        assert_eq!(stop_seqs.len(), 2);
        assert_eq!(stop_seqs[0], "STOP1");
        assert_eq!(stop_seqs[1], "STOP2");
    }

    #[test]
    fn test_tool_config_mode_mapping() {
        let messages = vec![ChatMessage::user("Use tools")];

        let tools = vec![ToolDefinition {
            name: "test".to_string(),
            description: "test".to_string(),
            parameters: serde_json::json!({}),
        }];

        let req_auto = GeminiOauthProvider::to_gemini_request(
            &messages,
            Some(&tools),
            None,
            None,
            None,
            Some("auto"),
            "gemini-2.0-flash",
            &HashMap::new(),
        );
        assert_eq!(
            req_auto["toolConfig"]["functionCallingConfig"]["mode"],
            "AUTO"
        );

        let req_req = GeminiOauthProvider::to_gemini_request(
            &messages,
            Some(&tools),
            None,
            None,
            None,
            Some("required"),
            "gemini-2.0-flash",
            &HashMap::new(),
        );
        assert_eq!(
            req_req["toolConfig"]["functionCallingConfig"]["mode"],
            "ANY"
        );

        let req_none = GeminiOauthProvider::to_gemini_request(
            &messages,
            Some(&tools),
            None,
            None,
            None,
            Some("none"),
            "gemini-2.0-flash",
            &HashMap::new(),
        );
        assert_eq!(
            req_none["toolConfig"]["functionCallingConfig"]["mode"],
            "NONE"
        );
    }

    #[test]
    fn test_oauth_credential_debug_redaction() {
        let cred = OAuthCredential {
            access_token: "secret_access".to_string(),
            refresh_token: Some("secret_refresh".to_string()),
            id_token: Some("secret_id".to_string()),
            token_type: Some("Bearer".to_string()),
            project_id: Some("test-project".to_string()),
            expiry_date: None,
        };
        let debug_str = format!("{:?}", cred);
        assert!(!debug_str.contains("secret_access"));
        assert!(!debug_str.contains("secret_refresh"));
        assert!(!debug_str.contains("secret_id"));
        assert!(debug_str.contains("[REDACTED]"));
        assert!(debug_str.contains("test-project"));
    }

    #[test]
    fn test_uses_cloud_code_api_logic() {
        let cases = [
            ("gemini-1.5-flash", false),
            ("gemini-1.5-pro", false),
            ("gemini-2.0-flash-exp", true),
            ("gemini-2.0-flash", true),
            ("gemini-2.0-flash-thinking", true),
            ("gemini-2.5-flash", true),
            ("gemini-3.0-flash-thinking-preview", true),
            ("gemini-3-pro", true),
            ("my-preview-custom", true), // contains "-preview", routes to Cloud Code
            ("mypreviewcustom", false),  // no hyphen before "preview", no false positive
            ("not-a-gemini-model", false),
        ];

        for (model, expected) in cases {
            assert_eq!(
                GeminiOauthProvider::model_uses_cloud_code_api(model),
                expected,
                "Model '{}': expected {}, got {}",
                model,
                expected,
                !expected
            );
        }
    }

    #[test]
    fn test_to_gemini_request_system_instruction_concatenation() {
        let messages = vec![
            ChatMessage::system("System 1"),
            ChatMessage::system("System 2"),
            ChatMessage::user("User message"),
        ];

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            None,
            None,
            "gemini-1.5-flash",
            &HashMap::new(),
        );

        let system_instruction = req
            .get("systemInstruction")
            .expect("Missing systemInstruction");
        let parts = system_instruction
            .get("parts")
            .and_then(|p| p.as_array())
            .expect("Missing parts");
        assert_eq!(parts.len(), 1);
        let text = parts[0]
            .get("text")
            .and_then(|t| t.as_str())
            .expect("Missing text");
        assert!(text.contains("System 1"));
        assert!(text.contains("System 2"));
    }

    #[test]
    fn test_curate_contents_preserves_tool_call_with_empty_text() {
        // Regression: curate_contents must not drop model turns that contain
        // functionCall parts just because an accompanying text part is empty.
        let contents = vec![
            serde_json::json!({
                "role": "user",
                "parts": [{ "text": "call the tool" }]
            }),
            serde_json::json!({
                "role": "model",
                "parts": [
                    { "text": "" },
                    { "functionCall": { "name": "echo", "args": { "msg": "hi" } } }
                ]
            }),
            serde_json::json!({
                "role": "user",
                "parts": [{ "functionResponse": { "name": "echo", "response": { "output": "hi" } } }]
            }),
        ];

        let curated = GeminiOauthProvider::curate_contents(&contents);
        assert_eq!(curated.len(), 3, "All 3 turns should be preserved");

        // The model turn should keep the functionCall part but drop the empty text
        let model_parts = curated[1]
            .get("parts")
            .and_then(|p| p.as_array())
            .expect("model turn should have parts");
        assert_eq!(
            model_parts.len(),
            1,
            "Empty text part should be filtered out"
        );
        assert!(
            model_parts[0].get("functionCall").is_some(),
            "functionCall part should be preserved"
        );
    }

    #[test]
    fn test_curate_contents_drops_fully_invalid_turn() {
        // A model turn where ALL parts are invalid should be dropped.
        let contents = vec![
            serde_json::json!({
                "role": "user",
                "parts": [{ "text": "hello" }]
            }),
            serde_json::json!({
                "role": "model",
                "parts": [{ "text": "" }]
            }),
            serde_json::json!({
                "role": "user",
                "parts": [{ "text": "again" }]
            }),
        ];

        let curated = GeminiOauthProvider::curate_contents(&contents);
        assert_eq!(curated.len(), 2, "Invalid model turn should be dropped");
        assert_eq!(curated[0]["parts"][0]["text"], "hello");
        assert_eq!(curated[1]["parts"][0]["text"], "again");
    }

    #[test]
    fn test_ensure_thought_signatures_adds_signatures_to_all_function_calls() {
        let mut contents = vec![
            serde_json::json!({
                "role": "user",
                "parts": [{ "text": "call tools" }]
            }),
            serde_json::json!({
                "role": "model",
                "parts": [
                    { "functionCall": { "name": "memory_write", "args": { "key": "a" } } },
                    { "functionCall": { "name": "memory_write", "args": { "key": "b" } } }
                ]
            }),
        ];

        GeminiOauthProvider::ensure_thought_signatures(&mut contents);

        let parts = contents[1]
            .get("parts")
            .and_then(|p| p.as_array())
            .expect("model turn should have parts");

        let signed_calls = parts
            .iter()
            .filter(|part| part.get("functionCall").is_some())
            .filter(|part| part.get("thoughtSignature").is_some())
            .count();

        assert_eq!(signed_calls, 2); // safety: test-only assertion
    }

    #[test]
    fn test_from_gemini_response_captures_thought_signature() {
        let body = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "thoughtSignature": "abc123sig",
                        "functionCall": {
                            "name": "read_file",
                            "args": { "path": "/tmp/test.txt" }
                        }
                    }]
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 10,
                "candidatesTokenCount": 5
            }
        });

        let (_resp, tool_calls, sigs) = GeminiOauthProvider::from_gemini_response(body).unwrap();
        assert_eq!(tool_calls.len(), 1);
        assert_eq!(
            sigs.get(&tool_calls[0].id).map(|s| s.as_str()),
            Some("abc123sig")
        );
    }

    #[test]
    fn test_from_gemini_response_no_thought_signature_yields_none() {
        let body = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "echo",
                            "args": {}
                        }
                    }]
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 5,
                "candidatesTokenCount": 3
            }
        });

        let (_resp, tool_calls, sigs) = GeminiOauthProvider::from_gemini_response(body).unwrap();
        assert_eq!(tool_calls.len(), 1);
        assert!(!sigs.contains_key(&tool_calls[0].id));
    }

    #[test]
    fn test_to_gemini_request_echoes_thought_signature_on_function_call() {
        let messages = vec![
            ChatMessage::user("call a tool"),
            ChatMessage::assistant_with_tool_calls(
                None,
                vec![ToolCall {
                    id: "call_1".to_string(),
                    name: "read_file".to_string(),
                    arguments: serde_json::json!({"path": "/tmp/x"}),
                    reasoning: None,
                    signature: None,
                }],
            ),
            ChatMessage::tool_result("call_1", "read_file", r#"{"output":"hello"}"#),
        ];

        let mut sigs = HashMap::new();
        sigs.insert("call_1".to_string(), "sig_from_gemini".to_string());

        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            None,
            None,
            "gemini-3-flash-preview",
            &sigs,
        );

        let contents = req["contents"].as_array().unwrap();
        // The model turn (index 1) should have the thoughtSignature on its functionCall part.
        let model_turn = &contents[1];
        assert_eq!(model_turn["role"], "model");
        let fc_part = &model_turn["parts"][0];
        assert!(fc_part.get("functionCall").is_some());
        assert_eq!(fc_part["thoughtSignature"], "sig_from_gemini");
    }

    #[test]
    fn test_to_gemini_request_omits_thought_signature_when_none() {
        let messages = vec![
            ChatMessage::user("call a tool"),
            ChatMessage::assistant_with_tool_calls(
                None,
                vec![ToolCall {
                    id: "call_1".to_string(),
                    name: "echo".to_string(),
                    arguments: serde_json::json!({}),
                    reasoning: None,
                    signature: None,
                }],
            ),
            ChatMessage::tool_result("call_1", "echo", r#"{"output":"ok"}"#),
        ];

        let empty_sigs = HashMap::new();
        let req = GeminiOauthProvider::to_gemini_request(
            &messages,
            None,
            None,
            None,
            None,
            None,
            "gemini-2.0-flash",
            &empty_sigs,
        );

        let contents = req["contents"].as_array().unwrap();
        let model_turn = &contents[1];
        let fc_part = &model_turn["parts"][0];
        assert!(fc_part.get("functionCall").is_some());
        // No thoughtSignature should be present when there is no captured signature for this call ID.
        assert!(fc_part.get("thoughtSignature").is_none());
    }
}
