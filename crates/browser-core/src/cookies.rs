//! Which cookies a time range clears. Chromium's cookie manager lists every cookie with the
//! time it was created and lets the caller name the ones to delete; this is the caller's rule.

/// Seconds from 1601-01-01, which Chromium counts its times from, to 1970-01-01.
const CHROMIUM_EPOCH_TO_UNIX: i64 = 11_644_473_600;

/// Whether a cookie created at `created` falls in the range that starts at `since`.
///
/// `created` is Chromium's own time: microseconds since 1601-01-01 UTC, as a cookie's
/// `creation` is. `since` is seconds since 1970-01-01, as the history's range is. A range runs
/// to now, so a cookie made after `since` is in it, and a cookie with no creation time (zero,
/// or before the range's own epoch) is not: only what is known to be new is deleted.
pub fn cookie_created_since(created: i64, since: u64) -> bool {
    if created <= 0 {
        return false;
    }
    let created = (created / 1_000_000).saturating_sub(CHROMIUM_EPOCH_TO_UNIX);
    created >= 0 && created as u64 >= since
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cookie created `seconds` after the Unix epoch, as Chromium writes the time.
    fn made_at(seconds: i64) -> i64 {
        (seconds + CHROMIUM_EPOCH_TO_UNIX) * 1_000_000
    }

    #[test]
    fn a_cookie_is_in_a_range_that_began_before_it_was_made() {
        let now = 1_800_000_000_i64;
        let since = (now - 3600) as u64;
        assert!(cookie_created_since(made_at(now - 60), since));
        assert!(cookie_created_since(made_at(now), since));
        // The second the range begins is in it; the one before is not.
        assert!(cookie_created_since(made_at(now - 3600), since));
        assert!(!cookie_created_since(made_at(now - 3601), since));
        assert!(!cookie_created_since(made_at(now - 86_400 * 3), since));
        // A clock set ahead made it in the range's future, which is still the range.
        assert!(cookie_created_since(made_at(now + 7200), since));
    }

    #[test]
    fn the_four_ranges_keep_what_is_older_than_each() {
        let now = 1_800_000_000_i64;
        let (hour, day, week, weeks) = (3600, 24 * 3600, 7 * 24 * 3600, 28 * 24 * 3600);
        // A cookie made two days ago: in the week and the four weeks, not in the hour or day.
        let cookie = made_at(now - 2 * day);
        let ranges = [(hour, false), (day, false), (week, true), (weeks, true)];
        for (length, expected) in ranges {
            assert_eq!(
                cookie_created_since(cookie, (now - length) as u64),
                expected,
                "range of {length} seconds"
            );
        }
    }

    #[test]
    fn a_cookie_whose_age_is_unknown_is_left_alone() {
        assert!(!cookie_created_since(0, 0));
        assert!(!cookie_created_since(-5, 0));
        // Before 1970, by Chromium's clock: not a time a cookie was made at.
        assert!(!cookie_created_since(made_at(-1), 0));
        assert!(cookie_created_since(made_at(0), 0));
        assert!(!cookie_created_since(i64::MIN, 0));
        assert!(cookie_created_since(i64::MAX, 0));
    }
}
