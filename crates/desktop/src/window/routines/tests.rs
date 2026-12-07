use browser_core::{Moment, Routine, RoutineTarget};

use super::*;

pub(super) fn routine() -> Routine {
    let field = |name: &str, input: &str| RoutineTarget {
        role: "textbox".into(),
        name: name.into(),
        input: input.into(),
        ..RoutineTarget::default()
    };
    Routine::record(
        "Order tea",
        "https://tea.example/",
        vec![
            RoutineStep {
                action: RoutineAction::Navigate {
                    url: "https://tea.example/".into(),
                },
                page: String::new(),
            },
            RoutineStep {
                action: RoutineAction::Type {
                    target: field("Search", "search"),
                    text: "green tea".into(),
                    secret: false,
                },
                page: "https://tea.example/".into(),
            },
            RoutineStep {
                action: RoutineAction::Type {
                    target: field("Password", "password"),
                    text: "hunter2".into(),
                    secret: false,
                },
                page: "https://tea.example/login".into(),
            },
            RoutineStep {
                action: RoutineAction::Click {
                    target: RoutineTarget {
                        role: "button".into(),
                        name: "Pay now".into(),
                        tag: "button".into(),
                        ..RoutineTarget::default()
                    },
                },
                page: "https://tea.example/checkout".into(),
            },
        ],
        Moment::new(2026, 12, 6, 12, 0).unwrap(),
        &[],
    )
    .unwrap()
}

#[test]
fn a_routine_becomes_a_numbered_prompt_that_keeps_no_secret() {
    let (prompt, missing) =
        crate::locale::testing::drawn_in(false, || routine_prompt(&routine(), 0, None));
    assert!(missing.is_empty());
    assert!(prompt.starts_with("Do these steps on the web"), "{prompt}");
    assert!(prompt.contains("1. Open https://tea.example/"), "{prompt}");
    assert!(
        prompt.contains("2. Type “green tea” into “Search”"),
        "{prompt}"
    );
    assert!(
        prompt.contains("3. Ask me to type what goes into “Password” myself"),
        "{prompt}"
    );
    assert!(prompt.contains("4. Click “Pay now”"), "{prompt}");
    assert!(prompt.contains("Stop and ask me before paying"), "{prompt}");
    assert!(!prompt.contains("hunter2"));
}

#[test]
fn after_a_failure_the_prompt_says_where_it_stopped_and_lists_what_is_left() {
    let (prompt, _) = crate::locale::testing::drawn_in(false, || {
        routine_prompt(&routine(), 2, Some("“Password” was not found on the page."))
    });
    assert!(prompt.contains("the step 3 could not be done"), "{prompt}");
    assert!(!prompt.contains("1. Open"), "{prompt}");
    assert!(prompt.contains("3. Ask me to type"), "{prompt}");
    assert!(prompt.contains("4. Click “Pay now”"), "{prompt}");
}

#[test]
fn the_prompt_is_in_korean_for_every_part_of_it() {
    let (prompt, missing) = crate::locale::testing::drawn_in(true, || {
        routine_prompt(&routine(), 1, Some("failed"))
    });
    assert!(missing.is_empty(), "no Korean for: {missing:?}");
    assert!(!prompt.contains("Do these steps"), "{prompt}");
    assert!(prompt.contains("Pay now"), "{prompt}");
}
