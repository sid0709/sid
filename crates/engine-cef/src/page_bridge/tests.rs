use std::time::{Duration, Instant};

use super::*;
use super::{event::secure_origin, queue::Queue};

fn notification(title: &str) -> PageEvent {
    PageEvent::Notification {
        site: "example.com".into(),
        title: title.into(),
        body: String::new(),
        tag: String::new(),
    }
}

#[test]
fn reports_parse_from_the_page_script() {
    let event: PageEvent =
        serde_json::from_str(r#"{"kind":"media","playing":true,"active":true,"title":"Song"}"#)
            .unwrap();
    assert_eq!(
        event,
        PageEvent::Media {
            playing: true,
            active: true,
            title: "Song".into()
        }
    );
    assert!(serde_json::from_str::<PageEvent>(r#"{"kind":"other"}"#).is_err());
}

#[test]
fn a_media_report_without_active_is_not_media_the_person_can_resume() {
    // A page that only says it is not playing has no media: the browser shows no button.
    let event: PageEvent =
        serde_json::from_str(r#"{"kind":"media","playing":false,"title":"A page"}"#).unwrap();
    assert_eq!(
        event,
        PageEvent::Media {
            playing: false,
            active: false,
            title: "A page".into()
        }
    );
}

#[test]
fn email_focus_report_names_only_the_field_kind() {
    let event: PageEvent = serde_json::from_str(
        r#"{"kind":"fillfield","field":"email","origin":"https://untrusted.example"}"#,
    )
    .unwrap();
    assert_eq!(
        event,
        PageEvent::FillField {
            origin: String::new(),
            field: FillField::Email
        }
    );
}

#[test]
fn a_sign_in_parses_keeps_only_https_and_hides_its_password() {
    let event: PageEvent = serde_json::from_str(
        r#"{"kind":"login","user":"ana","password":"s3cret","origin":"https://evil.example"}"#,
    )
    .unwrap();
    let PageEvent::Login {
        origin,
        user,
        password,
    } = &event
    else {
        panic!("a sign-in");
    };
    assert!(origin.is_empty(), "the page never names the origin");
    assert_eq!((user.as_str(), password.as_str()), ("ana", "s3cret"));
    assert!(!format!("{event:?}").contains("s3cret"));
    assert_eq!(
        secure_origin("https://accounts.example:8443/login?next=/"),
        Some("https://accounts.example:8443".into())
    );
    assert_eq!(secure_origin("http://accounts.example/login"), None);
    assert_eq!(secure_origin("sid://settings"), None);
    let focus: PageEvent = serde_json::from_str(r#"{"kind":"newpassword"}"#).unwrap();
    assert!(matches!(focus, PageEvent::NewPassword { .. }));
    let field: PageEvent = serde_json::from_str(
        r#"{"kind":"fillfield","field":"card","origin":"https://evil.example"}"#,
    )
    .unwrap();
    assert_eq!(
        field,
        PageEvent::FillField {
            origin: String::new(),
            field: FillField::Card
        }
    );
    assert!(serde_json::from_str::<PageEvent>(r#"{"kind":"fillfield","field":"vault"}"#).is_err());
}

#[test]
fn only_the_latest_sign_in_of_a_page_waits() {
    let tab = browser_core::Tabs::default().open("https://example.com/".into());
    let mut queue = Queue::default();
    let now = Instant::now();
    for password in ["first", "second"] {
        let login = PageEvent::Login {
            origin: "https://example.com".into(),
            user: "ana".into(),
            password: password.into(),
        };
        queue.push(4, login, now);
    }
    let taken = queue.take(|_| Some(tab));
    assert_eq!(taken.len(), 1);
    assert!(matches!(&taken[0].1, PageEvent::Login { password, .. } if password == "second"));
}

#[test]
fn notifications_are_rate_limited_per_page() {
    let tab = browser_core::Tabs::default().open("https://example.com/".into());
    let mut queue = Queue::default();
    let start = Instant::now();
    queue.push(1, notification("a"), start);
    queue.push(1, notification("b"), start + Duration::from_millis(100));
    queue.push(2, notification("c"), start + Duration::from_millis(100));
    queue.push(1, notification("d"), start + NOTIFICATION_INTERVAL);
    let titles: Vec<_> = queue
        .take(|browser| (browser == 1).then_some(tab))
        .into_iter()
        .map(|(_, event)| match event {
            PageEvent::Notification { title, .. } => title,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(titles, ["a", "d"]);
    assert_eq!(queue.pending.len(), 1);
}

#[test]
fn only_the_latest_media_state_waits() {
    let mut queue = Queue::default();
    let now = Instant::now();
    for playing in [true, false, true] {
        queue.push(
            3,
            PageEvent::Media {
                playing,
                active: true,
                title: String::new(),
            },
            now,
        );
    }
    assert_eq!(queue.pending.len(), 1);
    assert!(matches!(
        queue.pending[0].event,
        PageEvent::Media { playing: true, .. }
    ));
}

#[test]
fn a_held_link_is_previewed_only_when_it_is_a_web_page() {
    let event: PageEvent =
        serde_json::from_str(r#"{"kind":"peek","address":"https://example.com/a?b=c"}"#).unwrap();
    assert_eq!(
        event,
        PageEvent::Peek {
            address: "https://example.com/a?b=c".into()
        }
    );
    assert_eq!(
        super::event::web_link("http://example.com/page"),
        Some("http://example.com/page".into())
    );
    for refused in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "sid://settings",
        "https://user:secret@example.com/",
        "data:text/html,hi",
        browser_core::NEW_TAB,
    ] {
        assert_eq!(super::event::web_link(refused), None, "{refused}");
    }
}

#[test]
fn only_the_latest_held_link_of_a_page_waits() {
    let tab = browser_core::Tabs::default().open("https://example.com/".into());
    let mut queue = Queue::default();
    let now = Instant::now();
    for address in ["https://a.example/", "https://b.example/"] {
        queue.push(
            5,
            PageEvent::Peek {
                address: address.into(),
            },
            now,
        );
    }
    let taken = queue.take(|_| Some(tab));
    assert_eq!(taken.len(), 1);
    assert!(matches!(&taken[0].1, PageEvent::Peek { address } if address == "https://b.example/"));
}

#[test]
fn a_page_says_whether_it_is_pinch_zoomed_and_only_the_latest_waits() {
    let event: PageEvent = serde_json::from_str(r#"{"kind":"zoom","zoomed":true}"#).unwrap();
    assert_eq!(event, PageEvent::Zoom { zoomed: true });
    let mut queue = Queue::default();
    let now = Instant::now();
    for zoomed in [true, false] {
        queue.push(6, PageEvent::Zoom { zoomed }, now);
    }
    assert_eq!(queue.pending.len(), 1);
    assert!(matches!(
        queue.pending[0].event,
        PageEvent::Zoom { zoomed: false }
    ));
}
