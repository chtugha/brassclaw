//! The one binary PostgreSQL adapter for the canonical host timestamp.
//! Wire/calendar/clock policy stay with their existing owners. No text casts
//! or changes to stored originals are required by the backing-type migration.

use brassclaw_host_api::Timestamp;
use bytes::BytesMut;
use std::error::Error;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};

/// Explicit persistence boundary. Domain DTOs keep the neutral Timestamp.
/// `Option<PgTimestamp>` uses the driver's ordinary SQL NULL handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PgTimestamp(pub Timestamp);

#[derive(Debug, thiserror::Error)]
#[error("timestamp cannot be represented by the PostgreSQL timestamp codec")]
struct TimestampCodecError;

impl From<Timestamp> for PgTimestamp {
    fn from(value: Timestamp) -> Self {
        Self(value)
    }
}
impl From<PgTimestamp> for Timestamp {
    fn from(value: PgTimestamp) -> Self {
        value.0
    }
}

impl ToSql for PgTimestamp {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Sync + Send>> {
        let base = Timestamp::from_timestamp(946_684_800, 0).ok_or(TimestampCodecError)?;
        // The original driver's signed duration is relative to J2000 and
        // truncates toward zero. Unix-microsecond flooring or a text cast
        // would change negative submicrosecond instants and leap seconds.
        let micros = i64::try_from(self.0.signed_nanos_since(base) / 1_000)
            .map_err(|_| TimestampCodecError)?;
        out.extend_from_slice(&micros.to_be_bytes());
        Ok(IsNull::No)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TIMESTAMPTZ
    }
    to_sql_checked!();
}

impl<'a> FromSql<'a> for PgTimestamp {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        let encoded: [u8; 8] = raw.try_into().map_err(|_| TimestampCodecError)?;
        let nanos = i128::from(i64::from_be_bytes(encoded)) * 1_000 + 946_684_800_000_000_000;
        Timestamp::from_unix_nanos(nanos)
            .map(Self)
            .ok_or_else(|| TimestampCodecError.into())
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TIMESTAMPTZ
    }
}
