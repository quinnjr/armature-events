//! Serde support for `OffsetDateTime` fields, byte-compatible with chrono.
//!
//! Up to the switch to `time`, this crate used `chrono`, which serializes a
//! `DateTime<Utc>` as RFC 3339 in UTC with a `Z` suffix and 0, 3, 6 or 9
//! fractional digits (whichever is the shortest that represents the value
//! exactly), e.g. `"2026-01-02T03:04:05.120Z"`. `time::serde::rfc3339` trims
//! fraction zeros instead (`.12`), so it would change the bytes stored and
//! sent. This module writes exactly chrono's form and parses any RFC 3339
//! timestamp (normalising it to UTC, as `DateTime<Utc>` did), so data written
//! before and after the switch is interchangeable.

use serde::{Deserialize, Deserializer, Serializer, de::Error as _, ser::Error as _};
use std::fmt::Write as _;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

/// Render `at` (converted to UTC) the way chrono rendered a `DateTime<Utc>`.
///
/// Returns `None` only if the instant cannot be represented in UTC (an
/// offset-shifted value at the very edge of `time`'s supported range).
pub(crate) fn format(at: OffsetDateTime) -> Option<String> {
    let at = at.checked_to_offset(UtcOffset::UTC)?;
    let year = at.year();
    let mut out = String::with_capacity(30);
    // `write!` into a `String` cannot fail.
    let _ = if (0..=9999).contains(&year) {
        write!(out, "{year:04}")
    } else {
        write!(out, "{year:+05}")
    };
    let _ = write!(
        out,
        "-{:02}-{:02}T{:02}:{:02}:{:02}",
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    );
    let nanos = at.nanosecond();
    let _ = if nanos == 0 {
        Ok(())
    } else if nanos.is_multiple_of(1_000_000) {
        write!(out, ".{:03}", nanos / 1_000_000)
    } else if nanos.is_multiple_of(1_000) {
        write!(out, ".{:06}", nanos / 1_000)
    } else {
        write!(out, ".{nanos:09}")
    };
    out.push('Z');
    Some(out)
}

/// Parse an RFC 3339 timestamp and normalise it to UTC.
pub(crate) fn parse(s: &str) -> Result<OffsetDateTime, String> {
    OffsetDateTime::parse(s, &Rfc3339)
        .map_err(|e| format!("invalid RFC 3339 timestamp {s:?}: {e}"))?
        .checked_to_offset(UtcOffset::UTC)
        .ok_or_else(|| format!("timestamp {s:?} is out of range in UTC"))
}

/// `#[serde(with = "crate::rfc3339")]` for `OffsetDateTime` fields.
pub(crate) fn serialize<S: Serializer>(at: &OffsetDateTime, s: S) -> Result<S::Ok, S::Error> {
    let text = format(*at).ok_or_else(|| S::Error::custom("timestamp is out of range in UTC"))?;
    s.serialize_str(&text)
}

/// `#[serde(with = "crate::rfc3339")]` for `OffsetDateTime` fields.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<OffsetDateTime, D::Error> {
    let text = String::deserialize(d)?;
    parse(&text).map_err(D::Error::custom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn formats_like_chrono() {
        assert_eq!(
            format(datetime!(2026-01-02 03:04:05 UTC)).unwrap(),
            "2026-01-02T03:04:05Z"
        );
        assert_eq!(
            format(datetime!(2026-01-02 03:04:05.12 UTC)).unwrap(),
            "2026-01-02T03:04:05.120Z"
        );
        assert_eq!(
            format(datetime!(2026-01-02 03:04:05.1234 UTC)).unwrap(),
            "2026-01-02T03:04:05.123400Z"
        );
        assert_eq!(
            format(datetime!(2026-01-02 03:04:05.000000001 UTC)).unwrap(),
            "2026-01-02T03:04:05.000000001Z"
        );
        // Non-UTC inputs are written in UTC, as `DateTime<Utc>` always was.
        assert_eq!(
            format(datetime!(2026-01-02 05:04:05 +02:00)).unwrap(),
            "2026-01-02T03:04:05Z"
        );
    }

    #[test]
    fn parses_and_normalises_to_utc() {
        let at = parse("2026-01-02T05:04:05.5+02:00").unwrap();
        assert_eq!(at, datetime!(2026-01-02 03:04:05.5 UTC));
        assert_eq!(at.offset(), UtcOffset::UTC);
        assert!(parse("not a timestamp").is_err());
    }
}
