use super::*;

#[test]
fn scheduled_and_foreground_runs_use_the_same_three_slots() {
    assert!(in_use(2, 0, 0) < MAX_ACTIVE);
    assert_eq!(in_use(2, 1, 0), MAX_ACTIVE);
    assert_eq!(in_use(0, 3, 0), MAX_ACTIVE);
    assert_eq!(in_use(1, 1, 1), MAX_ACTIVE);
    // Chats of two tabs, each with a run going on, take two slots.
    assert_eq!(in_use(1, 0, 2), MAX_ACTIVE);
}

#[test]
fn an_approval_never_moves_to_a_different_page() {
    let sites = ["example.org".into()];
    let original = "https://example.org/forms";
    assert!(approval_is_current(Some(original), original, &sites));
    assert!(!approval_is_current(
        Some("https://example.org/confirmation"),
        original,
        &sites
    ));
    assert!(!approval_is_current(None, original, &sites));
    let outside = "https://other.example/forms";
    assert!(!approval_is_current(Some(outside), outside, &sites));
}

#[test]
fn a_delayed_click_cannot_consume_the_next_approval() {
    let mut waiting = Some(Approval {
        id: 2,
        text: String::new(),
        address: "https://example.org/".into(),
        decision: Decision::Question("new-question".into()),
    });
    assert!(take_approval(&mut waiting, 1).is_none());
    assert!(take_approval(&mut waiting, 2).is_some());
    assert!(take_approval(&mut waiting, 2).is_none());
}

#[test]
fn a_paused_navigation_is_dispatched_only_on_resume() {
    let (sender, events) = std::sync::mpsc::channel();
    let (reply, received) = std::sync::mpsc::channel();
    let address = "https://example.org/";
    sender
        .send(Event::Navigate(
            NavigationCommand::Load(address.into()),
            reply,
        ))
        .unwrap();
    let mut deferred = None;
    assert!(
        next_background_event(&events, &mut deferred, true)
            .unwrap()
            .is_none()
    );
    assert!(
        next_background_event(&events, &mut deferred, true)
            .unwrap()
            .is_none()
    );
    let Some(Event::Navigate(NavigationCommand::Load(url), reply)) =
        next_background_event(&events, &mut deferred, false).unwrap()
    else {
        panic!("resuming dropped the deferred navigation");
    };
    assert_eq!(url, address);
    reply.send(Ok(serde_json::Value::Null)).unwrap();
    assert!(received.recv().unwrap().is_ok());
    assert!(
        next_background_event(&events, &mut deferred, false)
            .unwrap()
            .is_none()
    );
}

#[test]
fn finished_results_can_be_read_after_the_window_closes() {
    let directory = tempfile::tempdir().unwrap();
    let result = SavedResult {
        ending: Ending::Done("결과".into()),
        elapsed: 18,
    };
    result.write(directory.path()).unwrap();
    let saved = SavedResult::read(directory.path()).unwrap();
    assert_eq!(
        (saved.ending.label(), saved.ending.summary(), saved.elapsed),
        ("Done", "결과", 18)
    );
}
