//! Protocol timestamp contract.
//!
//! Timestamps represent absolute time in UTC.
//! Serialized as RFC 3339 UTC strings with millisecond precision.
//! Also stored internally as Unix milliseconds for deterministic comparison.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// Error for invalid timestamps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidTimestamp(pub String);

impl fmt::Display for InvalidTimestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid timestamp: {}", self.0)
    }
}

impl std::error::Error for InvalidTimestamp {}

/// Protocol timestamp — absolute time in UTC.
///
/// Internally stored as Unix milliseconds.
/// Serialized as RFC 3339 UTC string (e.g., `2026-07-27T12:34:56.789Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtocolTimestamp {
    /// Unix milliseconds since epoch.
    millis: i64,
}

impl ProtocolTimestamp {
    /// Unix epoch (zero timestamp).
    pub const EPOCH: Self = Self { millis: 0 };

    /// Create from Unix milliseconds.
    #[must_use]
    pub const fn from_millis(millis: i64) -> Self {
        Self { millis }
    }

    /// Get Unix milliseconds.
    #[must_use]
    pub const fn as_millis(self) -> i64 {
        self.millis
    }

    /// Create from system time (current UTC time).
    #[must_use]
    pub fn now() -> Self {
        let duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            millis: duration.as_millis() as i64,
        }
    }

    /// Returns true if this timestamp is before `other`.
    #[must_use]
    pub const fn is_before(self, other: Self) -> bool {
        self.millis < other.millis
    }

    /// Returns true if this timestamp is after `other`.
    #[must_use]
    pub const fn is_after(self, other: Self) -> bool {
        self.millis > other.millis
    }

    /// Returns the duration between two timestamps in milliseconds.
    #[must_use]
    pub const fn duration_millis(self, other: Self) -> i64 {
        other.millis - self.millis
    }
}

impl Serialize for ProtocolTimestamp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let s = millis_to_rfc3339(self.millis);
        serializer.serialize_str(&s)
    }
}

impl<'de> Deserialize<'de> for ProtocolTimestamp {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        millis_from_rfc3339(&s)
            .map(ProtocolTimestamp::from_millis)
            .map_err(serde::de::Error::custom)
    }
}

fn floor_div(a: i64, b: i64) -> i64 {
    let mut d = a / b;
    if (a ^ b) < 0 && d * b != a {
        d -= 1;
    }
    d
}

/// Convert Unix milliseconds to RFC 3339 UTC string.
fn millis_to_rfc3339(millis: i64) -> String {
    let secs = millis / 1000;
    let ms = millis % 1000;
    let ms = if ms < 0 { 0 } else { ms };

    // Use Hinnant's civil_from_days algorithm (reversed from days_from_civil)
    let days = secs / 86400;
    let z = days + 719468;
    let era = if z >= 0 {
        z / 146097
    } else {
        floor_div(z - 146096, 146097)
    };
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    let secs_in_day = ((secs % 86400) + 86400) % 86400;
    let hours = secs_in_day / 3600;
    let minutes = (secs_in_day % 3600) / 60;
    let seconds = secs_in_day % 60;

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, m, d, hours, minutes, seconds, ms
    )
}

/// Parse RFC 3339 UTC string to Unix milliseconds.
fn millis_from_rfc3339(s: &str) -> Result<i64, InvalidTimestamp> {
    if s.len() < 20 {
        return Err(InvalidTimestamp("too short".into()));
    }
    if !s.ends_with('Z') && !s.ends_with('z') {
        return Err(InvalidTimestamp("must end with Z for UTC".into()));
    }

    let year: i64 = s[0..4]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid year".into()))?;
    let month: i64 = s[5..7]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid month".into()))?;
    let day: i64 = s[8..10]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid day".into()))?;
    let hour: i64 = s[11..13]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid hour".into()))?;
    let minute: i64 = s[14..16]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid minute".into()))?;
    let second: i64 = s[17..19]
        .parse()
        .map_err(|_| InvalidTimestamp("invalid second".into()))?;

    let ms = if s.len() > 20 && s.as_bytes()[19] == b'.' {
        let ms_str = &s[20..s.len() - 1];
        let padded = format!("{ms_str:0<3}");
        padded[..3]
            .parse::<i64>()
            .map_err(|_| InvalidTimestamp("invalid milliseconds".into()))?
    } else {
        0
    };

    if !(1..=12).contains(&month) {
        return Err(InvalidTimestamp("month out of range".into()));
    }
    if !(1..=31).contains(&day) {
        return Err(InvalidTimestamp("day out of range".into()));
    }
    if !(0..=23).contains(&hour) {
        return Err(InvalidTimestamp("hour out of range".into()));
    }
    if !(0..=59).contains(&minute) {
        return Err(InvalidTimestamp("minute out of range".into()));
    }
    if !(0..=59).contains(&second) {
        return Err(InvalidTimestamp("second out of range".into()));
    }

    let secs = civil_to_epoch_secs(year, month, day, hour, minute, second);
    Ok(secs * 1000 + ms)
}

fn civil_to_epoch_secs(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> i64 {
    let mut adjusted_year = year;
    let mut adjusted_month = month;
    if adjusted_month <= 2 {
        adjusted_year -= 1;
        adjusted_month += 12;
    }
    let era = adjusted_year / 400;
    let yoe = adjusted_year - era * 400;
    let doy = (153 * (adjusted_month - 3) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let day_num = era * 146097 + doe - 719468;
    day_num * 86400 + hour * 3600 + minute * 60 + second
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_is_zero() {
        assert_eq!(ProtocolTimestamp::EPOCH.as_millis(), 0);
    }

    #[test]
    fn from_millis_roundtrip() {
        let ts = ProtocolTimestamp::from_millis(1_700_000_000_000);
        assert_eq!(ts.as_millis(), 1_700_000_000_000);
    }

    #[test]
    fn ordering() {
        let t1 = ProtocolTimestamp::from_millis(1000);
        let t2 = ProtocolTimestamp::from_millis(2000);
        assert!(t1.is_before(t2));
        assert!(t2.is_after(t1));
    }

    #[test]
    fn duration() {
        let t1 = ProtocolTimestamp::from_millis(1000);
        let t2 = ProtocolTimestamp::from_millis(3500);
        assert_eq!(t1.duration_millis(t2), 2500);
    }

    #[test]
    fn serialization_roundtrip() {
        let ts = ProtocolTimestamp::from_millis(1_700_000_000_000);
        let json = serde_json::to_string(&ts).unwrap();
        let parsed: ProtocolTimestamp = serde_json::from_str(&json).unwrap();
        assert_eq!(ts, parsed);
    }

    #[test]
    fn serialization_format() {
        let ts = ProtocolTimestamp::from_millis(1_700_000_000_000);
        let json = serde_json::to_string(&ts).unwrap();
        assert!(json.starts_with('"'));
        assert!(json.ends_with('"'));
        assert!(json.contains('Z'));
    }

    #[test]
    fn parse_valid_rfc3339() {
        let ts = millis_from_rfc3339("2026-07-27T12:34:56.789Z").unwrap();
        assert!(ts > 0);
    }

    #[test]
    fn parse_invalid_no_z() {
        assert!(millis_from_rfc3339("2026-07-27T12:34:56.789+00:00").is_err());
    }

    #[test]
    fn parse_invalid_short() {
        assert!(millis_from_rfc3339("2026").is_err());
    }

    #[test]
    fn parse_invalid_month() {
        assert!(millis_from_rfc3339("2026-13-01T00:00:00.000Z").is_err());
    }

    #[test]
    fn now_is_reasonable() {
        let now = ProtocolTimestamp::now();
        assert!(now.as_millis() > 1_700_000_000_000);
    }

    #[test]
    fn display_debug() {
        let ts = ProtocolTimestamp::from_millis(1000);
        let debug = format!("{ts:?}");
        assert!(debug.contains("ProtocolTimestamp"));
    }
}
