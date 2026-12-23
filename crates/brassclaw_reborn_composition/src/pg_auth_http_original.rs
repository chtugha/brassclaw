//! Shared private helpers of the existing PostgreSQL Auth original owner.
//! The caller holds its complete canonical secret lock set. These helpers
//! grant no transport authority and never perform external I/O.
use super::*;
use brassclaw_auth::Timestamp;
use brassclaw_secrets::{SecretCustodyMetadata, SecretCustodySource, SecretCustodyState};
use secrecy::{ExposeSecret, SecretString};

/// Lossless codec emitted only by the actual trusted host's Original port.
/// The byte representation is shared by callback and refresh custody.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawResponse {
    pub(super) request_started_at: Timestamp,
    #[serde(deserialize_with = "required_optional_observation")]
    pub(super) received_at: Option<Timestamp>,
    pub(super) response: NetworkResponse,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NetworkResponse {
    pub(super) status: u16,
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: Vec<u8>,
    pub(super) usage: NetworkUsage,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NetworkUsage {
    request_bytes: u64,
    response_bytes: u64,
    resolved_ip: Option<std::net::IpAddr>,
}
/// Existing originals always contained this field. New unobserved returns
/// encode explicit null; omission is not silently accepted as a legacy shape.
pub(super) fn required_optional_observation<'de, D>(
    deserializer: D,
) -> Result<Option<Timestamp>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<Timestamp>::deserialize(deserializer)
}

impl RawResponse {
    pub(super) fn encode(&self) -> Result<SecretString, AuthProductError> {
        serde_json::to_string(self)
            .map(SecretString::from)
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
    pub(super) fn decode(value: &SecretString) -> Result<Self, AuthProductError> {
        serde_json::from_str(value.expose_secret()).map_err(|_| AuthProductError::BackendConflict)
    }
}

pub(super) fn original_context(
    actual: SecretCustodyMetadata,
    expected: &SecretCustodySource,
) -> Result<serde_json::Value, AuthProductError> {
    if actual.scope != expected.scope || actual.handle != expected.handle {
        return Err(AuthProductError::BackendConflict);
    }
    match actual.state {
        SecretCustodyState::Original { context } if actual.reference == expected.reference => {
            Ok(context)
        }
        SecretCustodyState::RetiredOriginal {
            original_reference,
            context,
        } if original_reference == expected.reference => Ok(context),
        _ => Err(AuthProductError::BackendConflict),
    }
}

impl PgAuthProductServices {
    pub(super) async fn authenticate_native_original(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &SecretCustodySource,
        context: serde_json::Value,
    ) -> Result<(), AuthProductError> {
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &selected.scope, &selected.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != selected.scope
            || actual.handle != selected.handle
            || actual.reference != selected.reference
            || actual.state != (SecretCustodyState::Original { context })
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    pub(super) async fn authenticate_native_original_history(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &SecretCustodySource,
        context: serde_json::Value,
    ) -> Result<(), AuthProductError> {
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &selected.scope, &selected.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if original_context(actual, selected)? != context {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    pub(super) async fn read_native_original_material(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        source: &SecretCustodySource,
        context: serde_json::Value,
        target: &SecretHandle,
    ) -> Result<SecretString, AuthProductError> {
        self.authenticate_native_original(tx, source, context)
            .await?;
        let selected = self
            .secret_store
            .put_retained_from_original_in_transaction(
                tx,
                source.scope.clone(),
                target.clone(),
                source.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &source.scope, target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        if actual.as_ref() != Some(&selected)
            || selected.scope != source.scope
            || selected.handle != *target
            || selected.state
                != (SecretCustodyState::Retained {
                    source: source.clone(),
                })
        {
            return Err(AuthProductError::BackendConflict);
        }
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                tx,
                &source.scope,
                target,
                &selected.reference,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        self.secret_store
            .consume_in_transaction(tx, &source.scope, lease.id)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
}

impl PgAuthProductServices {
    pub(super) async fn create_native_original_output(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        scope: &brassclaw_host_api::ResourceScope,
        handle: &SecretHandle,
        material: &SecretString,
        expires_at: Option<Timestamp>,
    ) -> Result<SecretCustodySource, AuthProductError> {
        let written = self
            .secret_store
            .put_with_expiry_if_record_reference_in_transaction(
                tx,
                scope.clone(),
                handle.clone(),
                material.clone(),
                expires_at,
                None,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if written.scope != *scope || written.handle != *handle {
            return Err(AuthProductError::BackendConflict);
        }
        let reference = self
            .secret_store
            .inspect_record_reference_in_transaction(tx, scope, handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let metadata = self
            .secret_store
            .inspect_runtime_metadata_in_transaction(tx, scope, handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if !metadata.runtime_eligible
            || metadata.expires_at != expires_at
            || !self
                .secret_store
                .inspect_matches_if_record_reference_in_transaction(
                    tx, scope, handle, &reference, material,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(SecretCustodySource {
            scope: scope.clone(),
            handle: handle.clone(),
            reference,
        })
    }
}

#[cfg(test)]
mod temporal_tests {
    use super::*;

    #[test]
    fn raw_reply_keeps_original_dated_wire_and_explicit_missing_observation() {
        let before: Timestamp = "1969-12-31T23:59:59.123456Z".parse().unwrap();
        let after: Timestamp = "1970-01-01T00:00:00Z".parse().unwrap();
        let mut raw = RawResponse {
            request_started_at: before,
            received_at: Some(after),
            response: NetworkResponse {
                status: 201,
                headers: vec![
                    ("x-repeat".into(), "a".into()),
                    ("x-repeat".into(), "b".into()),
                ],
                body: vec![0, 255],
                usage: NetworkUsage {
                    request_bytes: 10,
                    response_bytes: 2,
                    resolved_ip: None,
                },
            },
        };
        let material = raw.encode().unwrap();
        let original = r#"{"request_started_at":"1969-12-31T23:59:59.123456Z","received_at":"1970-01-01T00:00:00Z","response":{"status":201,"headers":[["x-repeat","a"],["x-repeat","b"]],"body":[0,255],"usage":{"request_bytes":10,"response_bytes":2,"resolved_ip":null}}}"#;
        assert_eq!(material.expose_secret(), original);
        assert_eq!(
            RawResponse::decode(&material)
                .unwrap()
                .encode()
                .unwrap()
                .expose_secret(),
            original
        );
        raw.received_at = None;
        let undated = raw.encode().unwrap();
        let restored = RawResponse::decode(&undated).unwrap();
        assert!(restored.received_at.is_none());
        assert_eq!(restored.request_started_at, before);
        assert_eq!(restored.response.body, [0, 255]);
        assert_eq!(restored.response.headers, raw.response.headers);
        let mut missing: serde_json::Value = serde_json::from_str(undated.expose_secret()).unwrap();
        missing.as_object_mut().unwrap().remove("received_at");
        assert!(serde_json::from_value::<RawResponse>(missing).is_err());
    }
}
