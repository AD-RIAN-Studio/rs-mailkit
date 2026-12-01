//! Internal time helpers.
//!
//! `ts-mailkit` uses `Date.now()` for message IDs and
//! `new Date().getFullYear()` for the default footer. This module provides the
//! same values from the standard library, without a date/time dependency.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch.
pub(crate) fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

/// Current UTC calendar year.
pub(crate) fn current_year() -> i32 {
    year_from_days((now_millis() / 86_400_000) as i64)
}

/// Converts a count of days since 1970-01-01 into a UTC calendar year.
///
/// This is Howard Hinnant's `civil_from_days` algorithm, reduced to the year.
pub(crate) fn year_from_days(days_since_epoch: i64) -> i32 {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (if month <= 2 { y + 1 } else { y }) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_day_zero_is_1970() {
        assert_eq!(year_from_days(0), 1970);
    }

    #[test]
    fn day_20454_is_2026() {
        assert_eq!(year_from_days(20_454), 2026);
    }

    #[test]
    fn now_millis_is_non_zero() {
        assert!(now_millis() > 0);
    }
}
