//! What the Dangerous sites card says of the lists it warns by: where they come from, how many
//! addresses they hold, when they were checked, and what went wrong with one.

/// How the lists are: where they come from, how many addresses, when they were checked.
pub(super) fn safe_browsing_lists(status: &engine_cef::threats::Status) -> String {
    use crate::locale::{is_korean, phrase};

    // The feeds' names, joined the way the language joins two.
    let sources = engine_cef::threats::sources().join(if is_korean() { " 및 " } else { " and " });
    let mut detail = if status.ready {
        phrase(
            "{0} addresses from {1}, checked once a day.",
            &[&grouped(status.entries), &sources],
        )
    } else if status.updating {
        phrase("Downloading {}…", &[&sources])
    } else {
        phrase(
            "{} are downloaded when Sid can; until then no page is warned about.",
            &[&sources],
        )
    };
    if let Some(updated) = status.updated {
        detail.push(' ');
        detail.push_str(&phrase(
            "Last checked {}.",
            &[&crate::relative::ago(updated)],
        ));
    }
    for problem in &status.problems {
        detail.push(' ');
        detail.push_str(&feed_problem(problem));
    }
    detail
}

fn feed_problem(problem: &engine_cef::threats::FeedProblem) -> String {
    use crate::locale::{phrase, t};
    use engine_cef::threats::FeedError;

    let reason = match problem.kind {
        FeedError::Unreachable => t("not reachable").into(),
        FeedError::Http(code) => phrase("HTTP error {}", &[&code]),
        FeedError::Incomplete => t("too big or cut short").into(),
        FeedError::TooShort => t("too short to be a feed").into(),
        FeedError::NoAddresses => t("no addresses in it").into(),
        FeedError::CouldNotSave => t("could not save the new copy").into(),
    };
    phrase(
        if problem.has_cached_copy {
            "Could not update {} ({}). The last copy is used."
        } else {
            "Could not update {} ({}). This list is unavailable."
        },
        &[&problem.name, &reason],
    )
}

/// A number with a comma between its thousands.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use engine_cef::threats::{FeedError, FeedProblem, Status};

    use super::{grouped, safe_browsing_lists};

    #[test]
    fn numbers_have_commas_between_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(48_213), "48,213");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn the_lists_are_described_by_what_they_hold_and_what_went_wrong() {
        let none = Status::default();
        assert!(safe_browsing_lists(&none).contains("no page is warned about"));
        let loading = Status {
            updating: true,
            ..Status::default()
        };
        assert!(safe_browsing_lists(&loading).starts_with("Downloading URLhaus and OpenPhish"));
        let ready = Status {
            ready: true,
            entries: 12_345,
            updated: Some(std::time::SystemTime::now()),
            problems: vec![FeedProblem {
                name: "OpenPhish",
                kind: FeedError::Http(403),
                has_cached_copy: true,
            }],
            ..Status::default()
        };
        let text = safe_browsing_lists(&ready);
        assert!(
            text.starts_with("12,345 addresses from URLhaus and OpenPhish"),
            "{text}"
        );
        assert!(text.contains("Last checked now."), "{text}");
        assert!(
            text.ends_with("OpenPhish (HTTP error 403). The last copy is used."),
            "{text}"
        );
        let (text, missing) =
            crate::locale::testing::drawn_in(true, || safe_browsing_lists(&ready));
        assert!(missing.is_empty(), "{missing:?}");
        assert!(
            text.contains("OpenPhish 목록을 업데이트할 수 없습니다(HTTP 오류 403)"),
            "{text}"
        );
    }
}
