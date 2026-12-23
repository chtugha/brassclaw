//! Composition observations; parsing/arithmetic/SQL codecs remain in their
//! existing shared owners. Missing observations never become expired Auth.
use brassclaw_host_api::{Timestamp, checked_timestamp_from_system_time};

pub(crate) fn observe() -> Option<Timestamp> {
    checked_timestamp_from_system_time(std::time::SystemTime::now())
}

pub(crate) fn auth_now() -> Result<Timestamp, brassclaw_auth::AuthProductError> {
    observe().ok_or(brassclaw_auth::AuthProductError::BackendUnavailable)
}
