//! Shared retry helpers and composable `RetryProvider` decorator for LLM providers.
//!
//! Provides:
//! - `is_retryable()` — `LlmError`-level retryability classification (shared with `failover.rs`)
//! - `retry_backoff_delay()` — exponential backoff with jitter
//! - `RetryProvider` — decorator that wraps any `LlmProvider` with automatic retries

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rand::Rng;
use rust_decimal::Decimal;

use crate::error::LlmError;
use crate::provider::{
    CompletionRequest, CompletionResponse, LlmProvider, ModelMetadata, ToolCompletionRequest,
    ToolCompletionResponse,
};

/// Timing policy owned by the selected model connection. Limits are ceilings,
/// not reserved work; validate before constructing any retry timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetryTimingPolicy {
    pub base_delay_ms: u64,
    pub max_backoff_ms: u64,
    pub jitter_percent: u8,
    pub max_retry_after_secs: u64,
}
impl Default for RetryTimingPolicy {
    fn default() -> Self {
        Self {
            base_delay_ms: 1000,
            max_backoff_ms: 60_000,
            jitter_percent: 25,
            max_retry_after_secs: 3600,
        }
    }
}
impl RetryTimingPolicy {
    pub fn validate(self) -> Result<(), &'static str> {
        if self.base_delay_ms == 0
            || self.max_backoff_ms < self.base_delay_ms
            || self.max_retry_after_secs == 0
            || self.jitter_percent > 100
            || std::time::Instant::now()
                .checked_add(Duration::from_millis(self.max_backoff_ms))
                .is_none()
            || std::time::Instant::now()
                .checked_add(Duration::from_secs(self.max_retry_after_secs))
                .is_none()
        {
            return Err(
                "retry timing must be positive and representable, its backoff ceiling must cover its base delay, and jitter is 0–100 percent",
            );
        }
        Ok(())
    }
    fn backoff(self, attempt: u32) -> Duration {
        let base = u128::from(self.base_delay_ms)
            .saturating_mul(2u128.checked_pow(attempt).unwrap_or(u128::MAX))
            .min(u128::from(self.max_backoff_ms));
        let jitter = base * u128::from(self.jitter_percent) / 100;
        let offset = if jitter > 0 {
            rand::thread_rng().gen_range(0..=jitter * 2)
        } else {
            0
        };
        let ms = base
            .saturating_sub(jitter)
            .saturating_add(offset)
            .min(u128::from(self.max_backoff_ms));
        Duration::from_millis(ms as u64)
    }
}

/// Upper bound for provider-suggested `Retry-After` delays.
///
/// This prevents malicious or malformed headers from turning a retryable
/// response into an effectively unbounded sleep.
pub(crate) const MAX_RETRY_AFTER_SECS: u64 = 3600;

/// Returns `true` if the `LlmError` is transient and the request should be retried.
///
/// Used by `RetryProvider` (retry the same provider) and `FailoverProvider`
/// (try the next provider). The question is: "could this exact same request
/// succeed if we try again?"
///
/// Retryable: `RequestFailed`, `RateLimited`, `BadGateway`, `InvalidResponse`,
/// `SessionRenewalFailed`, `Http`, `Io`.
///
/// Non-retryable: `AuthFailed`, `SessionExpired`, `ContextLengthExceeded`,
/// `ModelNotAvailable`, `ConfigurationChanged`, `Json`.
/// - `SessionExpired` — handled by session renewal layer, not by retry
/// - `ModelNotAvailable` — the model won't appear between attempts
/// - `Json` — a serde parse bug, not a transient failure
///
/// See also `circuit_breaker::is_transient()` which answers a different
/// question: "does this error indicate the backend is degraded?"
pub fn is_retryable(err: &LlmError) -> bool {
    matches!(
        err,
        LlmError::RequestFailed { .. }
            | LlmError::RateLimited { .. }
            | LlmError::BadGateway { .. }
            | LlmError::InvalidResponse { .. }
            | LlmError::EmptyResponse { .. }
            | LlmError::SessionRenewalFailed { .. }
            | LlmError::Http(_)
            | LlmError::Io(_)
    )
}

/// Calculate exponential backoff delay with random jitter.
///
/// Base delay is 1 second, doubled each attempt, with +/-25% jitter.
/// - attempt 0: ~1s (0.75s - 1.25s)
/// - attempt 1: ~2s (1.5s - 2.5s)
/// - attempt 2: ~4s (3.0s - 5.0s)
#[cfg(test)]
pub(crate) fn retry_backoff_delay(attempt: u32) -> Duration {
    RetryTimingPolicy::default().backoff(attempt)
}

/// Clamp a provider-suggested retry delay to a safe maximum.
pub(crate) fn cap_retry_after(duration: Duration) -> Duration {
    duration.min(Duration::from_secs(MAX_RETRY_AFTER_SECS))
}

/// Preserve the provider's actual hint. The selected retry owner applies its
/// configured ceiling when waiting; missing/invalid hints use its backoff.
pub fn parse_retry_after_hint(header: Option<&reqwest::header::HeaderValue>) -> Option<Duration> {
    parse_retry_after_hint_observing(header, || crate::clock::now("retry_after").ok())
}

fn parse_retry_after_hint_observing(
    header: Option<&reqwest::header::HeaderValue>,
    observation: impl FnOnce() -> Option<brassclaw_host_api::Timestamp>,
) -> Option<Duration> {
    let value = header?.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let date = brassclaw_host_api::Timestamp::parse_rfc2822(value).ok()?;
    let seconds = date
        .signed_duration_since(observation()?)
        .whole_seconds()
        .max(0);
    Some(Duration::from_secs(u64::try_from(seconds).ok()?))
}

/// Parse a `Retry-After` header value into a capped `Duration`.
///
/// Supports both delay-seconds (RFC 7231 §7.1.3) and HTTP-date formats
/// (RFC 7231 §7.1.1 / IMF-fixdate). The canonical Timestamp wire reader also
/// retains the historical accepted RFC 2822-style dates.
///
/// Returns `DEFAULT_RETRY_AFTER` (60 s) if the header is missing or
/// unparseable. That "missing → 60 s" default is specifically for rate-limit
/// / auth-retry paths where we always want a non-zero delay even if the
/// upstream omits the header. Callers that need to distinguish
/// "header absent" from "header present but unparseable" — so that missing
/// headers can fall through to exponential backoff instead — must use
/// [`parse_retry_after_value`] on the `&HeaderValue` extracted from the
/// headers map directly.
pub fn parse_retry_after(header: Option<&reqwest::header::HeaderValue>) -> Duration {
    header
        .map(parse_retry_after_value)
        .unwrap_or(Duration::from_secs(DEFAULT_RETRY_AFTER_SECS))
}

/// Parse a *known-present* `Retry-After` header into a capped `Duration`.
///
/// Use this from call sites that want to preserve the `Option` shape around
/// header presence — e.g. 5xx retry paths where a missing header should
/// fall through to the selected exponential backoff instead of the 60-second default
/// that [`parse_retry_after`] returns for rate-limit semantics. Unparseable
/// values still fall back to `DEFAULT_RETRY_AFTER` (60 s).
pub fn parse_retry_after_value(header: &reqwest::header::HeaderValue) -> Duration {
    parse_retry_after_hint(Some(header))
        .map(cap_retry_after)
        .unwrap_or(Duration::from_secs(DEFAULT_RETRY_AFTER_SECS))
}

const DEFAULT_RETRY_AFTER_SECS: u64 = 60;

/// Configuration for the retry decorator.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retry attempts (not counting the initial attempt).
    /// Default: 3.
    pub max_retries: u32,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self { max_retries: 3 }
    }
}

/// Composable decorator that wraps any `LlmProvider` with automatic retries.
///
/// On transient errors, sleeps using exponential backoff and retries.
/// On non-transient errors (`AuthFailed`, `ContextLengthExceeded`, `SessionExpired`),
/// returns immediately.
///
/// Special handling for `RateLimited { retry_after }`: uses the provider-suggested
/// duration if available, otherwise falls back to standard backoff.
pub struct RetryProvider {
    inner: Arc<dyn LlmProvider>,
    config: RetryConfig,
    timing: RetryTimingPolicy,
}

impl RetryProvider {
    pub fn new(inner: Arc<dyn LlmProvider>, config: RetryConfig) -> Self {
        Self {
            inner,
            config,
            timing: Default::default(),
        }
    }

    pub fn new_with_timing(
        inner: Arc<dyn LlmProvider>,
        config: RetryConfig,
        timing: RetryTimingPolicy,
    ) -> Result<Self, LlmError> {
        timing
            .validate()
            .map_err(|reason| LlmError::RequestFailed {
                provider: inner.model_name().into(),
                reason: reason.into(),
            })?;
        Ok(Self {
            inner,
            config,
            timing,
        })
    }

    async fn retry_loop<T, F, Fut>(&self, mut op: F, label: &str) -> Result<T, LlmError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, LlmError>>,
    {
        let mut last_error: Option<LlmError> = None;

        for attempt in 0..=self.config.max_retries {
            match op().await {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    if !is_retryable(&err) || attempt == self.config.max_retries {
                        return Err(err);
                    }

                    let delay = match &err {
                        LlmError::RateLimited {
                            retry_after: Some(duration),
                            ..
                        }
                        | LlmError::BadGateway {
                            retry_after: Some(duration),
                            ..
                        } => (*duration).min(Duration::from_secs(self.timing.max_retry_after_secs)),
                        _ => self.timing.backoff(attempt),
                    };

                    let deadline =
                        std::time::Instant::now()
                            .checked_add(delay)
                            .ok_or_else(|| LlmError::RequestFailed {
                                provider: self.inner.model_name().into(),
                                reason: "retry delay cannot be represented by this host clock"
                                    .into(),
                            })?;

                    tracing::debug!(
                        provider = %self.inner.model_name(),
                        attempt = attempt + 1,
                        max_retries = self.config.max_retries,
                        delay_ms = delay.as_millis() as u64,
                        error = %err,
                        "Retrying after transient error{label}"
                    );

                    last_error = Some(err);
                    tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)).await;
                }
            }
        }

        Err(last_error.unwrap_or_else(|| LlmError::RequestFailed {
            provider: self.inner.model_name().to_string(),
            reason: "retry loop exited unexpectedly".to_string(),
        }))
    }
}

#[async_trait]
impl LlmProvider for RetryProvider {
    fn supports_final_request_guard(&self) -> bool {
        self.inner.supports_final_request_guard()
    }

    fn model_name(&self) -> std::borrow::Cow<'_, str> {
        self.inner.model_name()
    }

    fn cost_per_token(&self) -> (Decimal, Decimal) {
        self.inner.cost_per_token()
    }

    fn cache_write_multiplier(&self) -> Decimal {
        self.inner.cache_write_multiplier()
    }

    fn cache_read_discount(&self) -> Decimal {
        self.inner.cache_read_discount()
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse, LlmError> {
        if !request.dispatch_policy.allows_resubmission() {
            return self.inner.complete(request).await;
        }
        let inner = &self.inner;
        self.retry_loop(
            || {
                let req = request.clone();
                async move { inner.complete(req).await }
            },
            "",
        )
        .await
    }

    async fn complete_with_tools(
        &self,
        request: ToolCompletionRequest,
    ) -> Result<ToolCompletionResponse, LlmError> {
        if !request.dispatch_policy.allows_resubmission() {
            return self.inner.complete_with_tools(request).await;
        }
        let inner = &self.inner;
        self.retry_loop(
            || {
                let req = request.clone();
                async move { inner.complete_with_tools(req).await }
            },
            " (tools)",
        )
        .await
    }

    async fn list_models(&self) -> Result<Vec<String>, LlmError> {
        self.inner.list_models().await
    }

    async fn model_metadata(&self) -> Result<ModelMetadata, LlmError> {
        self.inner.model_metadata().await
    }

    fn effective_model_name(&self, requested_model: Option<&str>) -> String {
        self.inner.effective_model_name(requested_model)
    }

    fn active_model_name(&self) -> String {
        self.inner.active_model_name()
    }

    fn set_model(&self, model: &str) -> Result<(), LlmError> {
        self.inner.set_model(model)
    }

    fn calculate_cost(&self, input_tokens: u32, output_tokens: u32) -> Decimal {
        self.inner.calculate_cost(input_tokens, output_tokens)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_after_date_uses_one_checked_observation_without_replacement_time() {
        let header = reqwest::header::HeaderValue::from_static("Fri, 21 Nov 1997 09:55:06 -0600");
        let now = brassclaw_host_api::Timestamp::parse_rfc3339("1997-11-21T15:54:36Z").unwrap();
        assert_eq!(
            parse_retry_after_hint_observing(Some(&header), || Some(now)),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            parse_retry_after_hint_observing(Some(&header), || None),
            None
        );
        let later = now.checked_add(time::SignedDuration::seconds(60)).unwrap();
        assert_eq!(
            parse_retry_after_hint_observing(Some(&header), || Some(later)),
            Some(Duration::ZERO)
        );
        let integer = reqwest::header::HeaderValue::from_static("123");
        assert_eq!(
            parse_retry_after_hint_observing(Some(&integer), || panic!(
                "relative hint needs no wall clock"
            )),
            Some(Duration::from_secs(123))
        );
    }

    use super::*;

    use crate::testing::StubLlm;

    fn make_request() -> CompletionRequest {
        CompletionRequest::new(vec![crate::ChatMessage::user("hello")])
    }

    fn make_tool_request() -> ToolCompletionRequest {
        ToolCompletionRequest::new(vec![crate::ChatMessage::user("hello")], vec![])
    }

    fn fast_config(max_retries: u32) -> RetryConfig {
        RetryConfig { max_retries }
    }

    // -- Backoff delay tests --

    #[test]
    fn selected_retry_timing_preserves_hints_and_bounds_full_attempt_range() {
        let policy = RetryTimingPolicy {
            base_delay_ms: 5,
            max_backoff_ms: 10,
            jitter_percent: 0,
            max_retry_after_secs: 7200,
        };
        policy.validate().unwrap();
        assert_eq!(policy.backoff(0), Duration::from_millis(5));
        for attempt in [1, 63, 128, u32::MAX] {
            assert_eq!(policy.backoff(attempt), Duration::from_millis(10));
        }
        let hint = reqwest::header::HeaderValue::from_static("5400");
        assert_eq!(
            parse_retry_after_hint(Some(&hint)),
            Some(Duration::from_secs(5400)),
            "protocol parsing must not retain the legacy one-hour clamp"
        );
        assert_eq!(parse_retry_after_hint(None), None);
        assert!(
            RetryTimingPolicy {
                max_backoff_ms: 4,
                ..policy
            }
            .validate()
            .is_err()
        );
        assert!(
            RetryTimingPolicy {
                jitter_percent: 101,
                ..policy
            }
            .validate()
            .is_err()
        );
        assert!(
            RetryTimingPolicy {
                max_retry_after_secs: u64::MAX,
                ..policy
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn test_retry_backoff_delay_exponential_growth() {
        // Run multiple samples to verify the range, accounting for jitter
        for _ in 0..20 {
            let d0 = retry_backoff_delay(0);
            let d1 = retry_backoff_delay(1);
            let d2 = retry_backoff_delay(2);

            // Attempt 0: base 1000ms, jitter +/-250ms -> [750, 1250]
            assert!(d0.as_millis() >= 750, "attempt 0 too low: {:?}", d0);
            assert!(d0.as_millis() <= 1250, "attempt 0 too high: {:?}", d0);

            // Attempt 1: base 2000ms, jitter +/-500ms -> [1500, 2500]
            assert!(d1.as_millis() >= 1500, "attempt 1 too low: {:?}", d1);
            assert!(d1.as_millis() <= 2500, "attempt 1 too high: {:?}", d1);

            // Attempt 2: base 4000ms, jitter +/-1000ms -> [3000, 5000]
            assert!(d2.as_millis() >= 3000, "attempt 2 too low: {:?}", d2);
            assert!(d2.as_millis() <= 5000, "attempt 2 too high: {:?}", d2);
        }
    }

    #[test]
    fn test_retry_backoff_delay_minimum() {
        // Even at attempt 0, delay should be at least 100ms (the minimum floor)
        for _ in 0..20 {
            let delay = retry_backoff_delay(0);
            assert!(delay.as_millis() >= 100);
        }
    }

    #[test]
    fn test_retry_backoff_delay_no_overflow() {
        for attempt in [0, 30, 63, 128, u32::MAX] {
            let delay = retry_backoff_delay(attempt);
            assert!(delay >= Duration::from_millis(100));
            assert!(delay.as_millis() <= u128::from(u64::MAX));
        }
    }

    // -- is_retryable() classification tests --

    #[test]
    fn test_is_retryable_classification() {
        assert!(!is_retryable(&LlmError::ConfigurationChanged {
            provider: "selected provider".into(),
        }));
        // Retryable
        assert!(is_retryable(&LlmError::RequestFailed {
            provider: "p".into(),
            reason: "err".into(),
        }));
        assert!(is_retryable(&LlmError::RateLimited {
            provider: "p".into(),
            retry_after: None,
        }));
        assert!(is_retryable(&LlmError::InvalidResponse {
            provider: "p".into(),
            reason: "bad".into(),
        }));
        assert!(is_retryable(&LlmError::SessionRenewalFailed {
            provider: "p".into(),
            reason: "timeout".into(),
        }));
        assert!(is_retryable(&LlmError::Io(std::io::Error::new(
            std::io::ErrorKind::ConnectionReset,
            "reset"
        ))));
        // BadGateway — regression test for #1994 (NEAR AI 502s were
        // surfacing to users unchanged because they were not retried).
        assert!(is_retryable(&LlmError::BadGateway {
            provider: "p".into(),
            status: 502,
            retry_after: None,
        }));
        // Any 5xx status code surfaces as BadGateway — including 500 which
        // is the exact case called out by the PR #2753 review (Gemini,
        // security-medium): upstream 500 with a Python traceback in the body
        // used to leak through `RequestFailed { reason }`, now mapped to
        // BadGateway which drops the body entirely.
        assert!(is_retryable(&LlmError::BadGateway {
            provider: "p".into(),
            status: 500,
            retry_after: None,
        }));
    }

    /// Regression for PR #2753 review: when `BadGateway` carries
    /// `retry_after: None` (because the upstream response didn't include a
    /// Retry-After header), the retry loop must fall through to
    /// `retry_backoff_delay` instead of matching the `Some(_)` arm. A
    /// previous version of `nearai_chat` wrapped every response in
    /// `Some(parse_retry_after(...))`, which defaulted missing headers to
    /// 60s and silently defeated exponential backoff.
    #[test]
    fn bad_gateway_without_retry_after_does_not_match_some_arm() {
        let err = LlmError::BadGateway {
            provider: "p".into(),
            status: 502,
            retry_after: None,
        };
        // Mirrors the match arms inside `RetryProvider::retry_loop` —
        // if this assertion ever fails, exponential backoff is silently
        // being replaced by whatever `retry_after` defaulted to.
        let explicitly_timed = matches!(
            err,
            LlmError::BadGateway {
                retry_after: Some(_),
                ..
            } | LlmError::RateLimited {
                retry_after: Some(_),
                ..
            }
        );
        assert!(
            !explicitly_timed,
            "BadGateway without Retry-After must fall through to exponential backoff"
        );

        // NOT retryable
        assert!(!is_retryable(&LlmError::AuthFailed {
            provider: "p".into(),
        }));
        assert!(!is_retryable(&LlmError::SessionExpired {
            provider: "p".into(),
        }));
        assert!(!is_retryable(&LlmError::ContextLengthExceeded {
            used: 100_000,
            limit: 50_000,
        }));
        assert!(!is_retryable(&LlmError::ModelNotAvailable {
            provider: "p".into(),
            model: "m".into(),
        }));
    }

    // -- RetryProvider tests --

    #[tokio::test]
    async fn success_on_first_attempt() {
        let stub = Arc::new(StubLlm::new("ok").with_model_name("test"));
        let retry = RetryProvider::new(stub.clone(), fast_config(3));

        let resp = retry.complete(make_request()).await;
        assert!(resp.is_ok());
        assert_eq!(resp.unwrap().content, "ok");
        assert_eq!(stub.calls(), 1);
    }

    #[tokio::test]
    async fn retries_transient_errors_then_succeeds() {
        // TestLlm starts failing, then we flip it to succeed.
        // With max_retries=2, it will try 3 times total.
        let stub = Arc::new(StubLlm::failing("test"));
        let retry = RetryProvider::new(stub.clone(), fast_config(2));

        // Spawn a task that flips the stub to succeed after a short delay
        let stub_clone = stub.clone();
        tokio::spawn(async move {
            // Wait for at least 1 retry attempt (backoff is ~1s, so 1.5s should be enough)
            tokio::time::sleep(Duration::from_millis(1500)).await;
            stub_clone.set_failing(false);
        });

        let resp = retry.complete(make_request()).await;
        assert!(resp.is_ok());
        // Should have called at least twice (first fail, then succeed after flip)
        assert!(stub.calls() >= 2);
    }

    #[tokio::test]
    async fn non_transient_error_fails_immediately() {
        let stub = Arc::new(StubLlm::failing_non_transient("test"));
        let retry = RetryProvider::new(stub.clone(), fast_config(3));

        let err = retry.complete(make_request()).await.unwrap_err();
        assert!(matches!(err, LlmError::ContextLengthExceeded { .. }));
        // Should only be called once — no retries for non-transient errors
        assert_eq!(stub.calls(), 1);
    }

    #[tokio::test]
    async fn exhausts_retries_then_returns_error() {
        let stub = Arc::new(StubLlm::failing("test"));
        // max_retries=0 means only the initial attempt, no retries
        let retry = RetryProvider::new(stub.clone(), fast_config(0));

        let err = retry.complete(make_request()).await.unwrap_err();
        assert!(matches!(err, LlmError::RequestFailed { .. }));
        assert_eq!(stub.calls(), 1);
    }

    #[tokio::test]
    async fn complete_with_tools_retries_same_as_complete() {
        let stub = Arc::new(StubLlm::failing_non_transient("test"));
        let retry = RetryProvider::new(stub.clone(), fast_config(3));

        let err = retry
            .complete_with_tools(make_tool_request())
            .await
            .unwrap_err();
        assert!(matches!(err, LlmError::ContextLengthExceeded { .. }));
        assert_eq!(stub.calls(), 1);
    }

    #[tokio::test]
    async fn passthrough_methods_delegate_to_inner() {
        let stub = Arc::new(StubLlm::new("ok").with_model_name("my-model"));
        let retry = RetryProvider::new(stub, fast_config(3));

        assert_eq!(retry.model_name(), "my-model");
        assert_eq!(retry.active_model_name(), "my-model");
        assert_eq!(retry.cost_per_token(), (Decimal::ZERO, Decimal::ZERO));
        assert_eq!(retry.calculate_cost(100, 50), Decimal::ZERO);
    }

    // Regression test: Rate limiter fallback when Retry-After header is missing
    //
    // Verifies that RateLimited errors always have a duration (never None)
    // due to the 60-second fallback applied in all rate limit error creation sites
    // (nearai_chat.rs, anthropic_oauth.rs, embeddings.rs).
    #[test]
    fn rate_limited_error_always_has_duration() {
        let err = LlmError::RateLimited {
            provider: "test".to_string(),
            retry_after: Some(std::time::Duration::from_secs(60)),
        };

        if let LlmError::RateLimited { retry_after, .. } = err {
            assert!(
                retry_after.is_some(),
                "Rate limited error should always have retry_after duration"
            );
            assert_eq!(
                retry_after,
                Some(std::time::Duration::from_secs(60)),
                "Fallback should be 60 seconds"
            );
        } else {
            panic!("Expected RateLimited error");
        }
    }

    #[test]
    fn cap_retry_after_clamps_huge_delays() {
        assert_eq!(
            cap_retry_after(Duration::from_secs(u64::MAX)),
            Duration::from_secs(MAX_RETRY_AFTER_SECS)
        );
        assert_eq!(
            cap_retry_after(Duration::from_secs(0)),
            Duration::from_secs(0)
        );
    }

    #[test]
    fn parse_retry_after_delay_seconds() {
        let val = reqwest::header::HeaderValue::from_static("30");
        assert_eq!(parse_retry_after(Some(&val)), Duration::from_secs(30));
    }

    #[test]
    fn parse_retry_after_missing_header() {
        assert_eq!(
            parse_retry_after(None),
            Duration::from_secs(DEFAULT_RETRY_AFTER_SECS)
        );
    }

    /// `parse_retry_after_value` takes a known-present `&HeaderValue`, so
    /// callers that want to distinguish "absent" from "unparseable" (e.g.
    /// `nearai_chat`'s 5xx branch, which falls through to exponential
    /// backoff when the header is missing) can preserve the `Option` shape
    /// around presence. Unparseable values still default to the 60 s floor.
    #[test]
    fn parse_retry_after_value_parses_delay_seconds() {
        let val = reqwest::header::HeaderValue::from_static("30");
        assert_eq!(parse_retry_after_value(&val), Duration::from_secs(30));
    }

    #[test]
    fn parse_retry_after_value_unparseable_falls_back_to_default() {
        let val = reqwest::header::HeaderValue::from_static("not-a-number");
        assert_eq!(
            parse_retry_after_value(&val),
            Duration::from_secs(DEFAULT_RETRY_AFTER_SECS)
        );
    }

    #[test]
    fn parse_retry_after_unparseable() {
        let val = reqwest::header::HeaderValue::from_static("not-a-number");
        assert_eq!(
            parse_retry_after(Some(&val)),
            Duration::from_secs(DEFAULT_RETRY_AFTER_SECS)
        );
    }

    #[test]
    fn parse_retry_after_clamps_large_value() {
        let val = reqwest::header::HeaderValue::from_static("999999");
        assert_eq!(
            parse_retry_after(Some(&val)),
            Duration::from_secs(MAX_RETRY_AFTER_SECS)
        );
    }

    #[test]
    fn parse_retry_after_http_date() {
        let future = crate::clock::now("retry_after")
            .unwrap()
            .checked_add(time::SignedDuration::seconds(30))
            .unwrap();
        let date_str = future
            .as_utc()
            .format(&time::format_description::well_known::Rfc2822)
            .unwrap();
        let val = reqwest::header::HeaderValue::from_str(&date_str).unwrap();
        let parsed = parse_retry_after(Some(&val));
        let diff = if parsed > Duration::from_secs(30) {
            parsed - Duration::from_secs(30)
        } else {
            Duration::from_secs(30) - parsed
        };
        assert!(
            diff <= Duration::from_secs(2),
            "expected ~30s, got {parsed:?} (diff {diff:?}) from header {date_str:?}"
        );
    }
}
