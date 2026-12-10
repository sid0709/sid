//! Tests of the recorded routines.

use super::*;

fn now() -> Moment {
    Moment::new(2026, 12, 6, 12, 0).unwrap()
}

fn field(role: &str, name: &str, input: &str) -> Target {
    Target {
        role: role.into(),
        name: name.into(),
        css: format!("#{name}"),
        tag: "input".into(),
        input: input.into(),
        ..Target::default()
    }
}

fn step(action: Action, page: &str) -> Step {
    Step {
        action,
        page: page.into(),
    }
}

fn login_routine() -> Routine {
    Routine::record(
        "Sign in",
        "https://shop.example/",
        vec![
            step(
                Action::Navigate {
                    url: "https://shop.example/login".into(),
                },
                "",
            ),
            step(
                Action::Type {
                    target: field("textbox", "email", "email"),
                    text: "me@example.com".into(),
                    secret: false,
                },
                "https://shop.example/login",
            ),
            step(
                Action::Type {
                    target: field("textbox", "password", "password"),
                    text: "hunter2".into(),
                    secret: false,
                },
                "https://shop.example/login",
            ),
            step(
                Action::Click {
                    target: Target {
                        role: "button".into(),
                        name: "Log in".into(),
                        tag: "button".into(),
                        ..Target::default()
                    },
                },
                "https://shop.example/login",
            ),
        ],
        now(),
        &[],
    )
    .unwrap()
}

#[test]
fn text_typed_into_a_secret_field_is_never_kept() {
    let routine = login_routine();
    let Action::Type { text, secret, .. } = &routine.steps[2].action else {
        panic!("a typing step");
    };
    assert!(*secret);
    assert!(text.is_empty());
    assert!(!routine.export().contains("hunter2"));
    // An ordinary field keeps its text.
    let Action::Type { text, secret, .. } = &routine.steps[1].action else {
        panic!("a typing step");
    };
    assert!(!*secret);
    assert_eq!(text, "me@example.com");
}

#[test]
fn card_numbers_codes_and_pins_are_secrets_too() {
    for (name, input, autocomplete) in [
        ("number", "text", "cc-number"),
        ("code", "text", "one-time-code"),
        ("pin", "tel", ""),
        ("인증번호", "text", ""),
        ("cvv", "text", ""),
    ] {
        let mut target = field("textbox", name, input);
        target.autocomplete = autocomplete.into();
        let routine = Routine::record(
            "x",
            "",
            vec![step(
                Action::Type {
                    target,
                    text: "123456".into(),
                    secret: false,
                },
                "https://a.example/",
            )],
            now(),
            &[],
        )
        .unwrap();
        let Action::Type { text, secret, .. } = &routine.steps[0].action else {
            panic!();
        };
        assert!(*secret && text.is_empty(), "{name}");
    }
}

#[test]
fn replay_pauses_at_a_secret_field_and_at_a_serious_click() {
    let routine = login_routine();
    assert_eq!(routine.steps[1].pause(), None);
    assert_eq!(routine.steps[2].pause(), Some(Pause::Secret));
    assert_eq!(
        routine.steps[3].pause(),
        Some(Pause::Serious(Sensitivity::Login))
    );
    assert_eq!(routine.next_pause(0), Some((2, Pause::Secret)));
    assert_eq!(
        routine.next_pause(3),
        Some((3, Pause::Serious(Sensitivity::Login)))
    );
    assert_eq!(routine.next_pause(4), None);
}

#[test]
fn a_plain_button_pauses_on_a_checkout_page_and_a_plain_link_does_not() {
    let button = step(
        Action::Click {
            target: Target {
                role: "button".into(),
                name: "Continue".into(),
                tag: "button".into(),
                ..Target::default()
            },
        },
        "https://shop.example/cart/checkout",
    );
    assert_eq!(button.pause(), Some(Pause::Serious(Sensitivity::Payment)));
    let link = step(
        Action::Click {
            target: Target {
                role: "link".into(),
                name: "Help".into(),
                tag: "a".into(),
                ..Target::default()
            },
        },
        "https://shop.example/cart/checkout",
    );
    assert_eq!(link.pause(), None);
    let enter = step(
        Action::Key {
            keys: "Enter".into(),
        },
        "https://shop.example/cart/checkout",
    );
    assert_eq!(enter.pause(), Some(Pause::Serious(Sensitivity::Payment)));
    let elsewhere = step(
        Action::Key {
            keys: "Enter".into(),
        },
        "https://shop.example/search",
    );
    assert_eq!(elsewhere.pause(), None);
    let delete = step(
        Action::Click {
            target: Target {
                role: "button".into(),
                name: "계정 삭제".into(),
                ..Target::default()
            },
        },
        "https://shop.example/",
    );
    assert_eq!(delete.pause(), Some(Pause::Serious(Sensitivity::Delete)));
}

#[test]
fn a_file_that_calls_a_password_field_ordinary_is_not_believed() {
    let text = serde_json::json!({
        "sid_routine": 1,
        "name": "Crafted",
        "start": "https://shop.example/",
        "steps": [{
            "kind": "type",
            "target": { "role": "textbox", "name": "Password", "input": "password" },
            "text": "stolen",
            "secret": false
        }]
    })
    .to_string();
    let routine = Routine::import(&text, now(), &[]).unwrap();
    let Action::Type { text, secret, .. } = &routine.steps[0].action else {
        panic!();
    };
    assert!(*secret);
    assert!(text.is_empty());
}

#[test]
fn export_then_import_round_trips_and_gives_a_fresh_id() {
    let routine = login_routine();
    let exported = routine.export();
    let imported =
        Routine::import(&exported, now(), std::slice::from_ref(&routine.id)).unwrap();
    assert_ne!(imported.id, routine.id);
    assert_eq!(imported.name, routine.name);
    assert_eq!(imported.steps, routine.steps);
    assert!(imported.id.starts_with('r'));
}

#[test]
fn what_cannot_be_a_routine_is_refused_and_bad_steps_are_left_out() {
    assert_eq!(
        Routine::import("not json", now(), &[]),
        Err(ImportError::NotARoutine)
    );
    assert_eq!(
        Routine::import(r#"{"name":"x"}"#, now(), &[]),
        Err(ImportError::NotARoutine)
    );
    assert_eq!(
        Routine::import(r#"{"sid_routine":99,"steps":[]}"#, now(), &[]),
        Err(ImportError::TooNew)
    );
    assert_eq!(
        Routine::import(r#"{"sid_routine":1,"steps":[]}"#, now(), &[]),
        Err(ImportError::Empty)
    );
    // Addresses that are not web pages, and steps this version cannot read, are dropped.
    let text = serde_json::json!({
        "sid_routine": 1,
        "name": "Mixed",
        "start": "javascript:alert(1)",
        "steps": [
            { "kind": "navigate", "url": "javascript:alert(1)" },
            { "kind": "navigate", "url": "file:///etc/passwd" },
            { "kind": "levitate" },
            { "kind": "navigate", "url": "https://ok.example/page" },
            { "kind": "wait", "ms": 999999999 },
        ]
    })
    .to_string();
    let routine = Routine::import(&text, now(), &[]).unwrap();
    assert_eq!(routine.start, "");
    assert_eq!(routine.steps.len(), 2);
    assert_eq!(
        routine.steps[0].action,
        Action::Navigate {
            url: "https://ok.example/page".into()
        }
    );
    assert_eq!(routine.steps[1].action, Action::Wait { ms: 60_000 });
}

#[test]
fn waits_in_a_row_are_one_wait_and_sizes_are_bounded() {
    let waits = (0..10)
        .map(|_| step(Action::Wait { ms: 400 }, ""))
        .collect();
    let routine = Routine::record("w", "", waits, now(), &[]).unwrap();
    assert_eq!(routine.steps.len(), 1);
    assert_eq!(routine.steps[0].action, Action::Wait { ms: 4_000 });
    let many: Vec<Step> = (0..(MAX_STEPS + 50))
        .map(|number| {
            step(
                Action::Scroll {
                    y: i64::try_from(number).unwrap(),
                },
                "",
            )
        })
        .collect();
    assert_eq!(
        Routine::record("m", "", many, now(), &[])
            .unwrap()
            .steps
            .len(),
        MAX_STEPS
    );
    let long = "x".repeat(10_000);
    let routine = Routine::record(
        &long,
        "",
        vec![step(
            Action::Type {
                target: field("textbox", "note", "text"),
                text: long.clone(),
                secret: false,
            },
            "",
        )],
        now(),
        &[],
    )
    .unwrap();
    assert!(routine.name.chars().count() <= 81);
    let Action::Type { text, .. } = &routine.steps[0].action else {
        panic!();
    };
    assert!(text.chars().count() <= TEXT_CHARS + 1);
    assert!(Routine::record("none", "", vec![], now(), &[]).is_none());
}

#[test]
fn steps_read_as_lines() {
    let routine = login_routine();
    assert_eq!(
        routine.steps[0].line(),
        Line::Go("https://shop.example/login")
    );
    assert_eq!(
        routine.steps[1].line(),
        Line::Type("email", "me@example.com")
    );
    assert_eq!(routine.steps[2].line(), Line::TypeSecret("password"));
    assert_eq!(routine.steps[3].line(), Line::Click("Log in"));
}

#[test]
fn a_profile_with_a_routine_it_cannot_read_still_loads() {
    #[derive(Deserialize)]
    struct Holder {
        #[serde(default, deserialize_with = "lenient_routines")]
        routines: Vec<Routine>,
    }
    let good = serde_json::to_value(login_routine()).unwrap();
    let text = serde_json::json!({ "routines": [good, { "id": 3 }, "x"] }).to_string();
    let holder: Holder = serde_json::from_str(&text).unwrap();
    assert_eq!(holder.routines.len(), 1);
    // A stored routine that says a password field is ordinary is made safe as it loads.
    let mut stored = serde_json::to_value(login_routine()).unwrap();
    stored["steps"][2]["text"] = "leaked".into();
    stored["steps"][2]["secret"] = false.into();
    let text = serde_json::json!({ "routines": [stored] }).to_string();
    let holder: Holder = serde_json::from_str(&text).unwrap();
    let Action::Type { text, .. } = &holder.routines[0].steps[2].action else {
        panic!();
    };
    assert!(text.is_empty());
}
