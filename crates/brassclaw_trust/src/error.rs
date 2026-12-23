//! Trust policy error type.
//!
//! `TrustError` is the failure surface for `TrustPolicy::evaluate` and
//! `PolicySource::evaluate`. The contract distinguishes three outcomes:
//! `Ok(Some)` (this source matched), `Ok(None)` (this source did not
//! recognize the package — fall through), and `Err(TrustError)` (real
//! evaluation failure such as a corrupt config or signature error).
//!
//! An unavailable clock is an evaluation failure before policy state changes,
//! never an unmatched source or a reason to grant a default ceiling.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TrustError {
    #[error("trust evaluation clock unavailable")]
    ClockUnavailable,

    #[error("trust policy invariant violation: {reason}")]
    InvariantViolation { reason: String },
}
