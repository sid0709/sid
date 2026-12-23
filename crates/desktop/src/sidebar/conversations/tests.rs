use super::*;
use crate::sidebar::entry::tests::in_a_panel;

#[test]
fn a_tab_gets_its_own_chat_and_a_run_keeps_the_tabs_it_went_to() {
    // The chat on screen claims the tab (it began there, or its run went there).
    assert_eq!(choose(true, true, None), Follow::Stay);
    assert_eq!(choose(true, true, Some(2)), Follow::Stay);
    // The first tab the panel follows takes the chat on screen.
    assert_eq!(choose(false, false, None), Follow::Adopt);
    // A tab whose chat waits gets it back, also when the chat on screen lost its tabs.
    assert_eq!(choose(false, true, Some(1)), Follow::Take(1));
    assert_eq!(choose(false, false, Some(0)), Follow::Take(0));
    // Any other tab begins a chat of its own.
    assert_eq!(choose(false, true, None), Follow::Begin);
}

#[test]
fn a_chat_is_worth_coming_back_to_once_something_was_said_or_is_going_on() {
    let mut chat = Conversation::default();
    assert!(!chat.worth_keeping());
    chat.transcript.push(Entry::User("Find a flight".into()));
    assert!(chat.worth_keeping());
}

#[test]
fn a_chat_claims_the_tabs_it_belongs_to() {
    let mut tabs = browser_core::Tabs::default();
    let first = tabs.open("https://example.com/".into());
    let second = tabs.open("https://example.org/".into());
    let chat = Conversation {
        belongs: vec![first],
        ..Conversation::default()
    };
    assert!(chat.claims(first));
    assert!(!chat.claims(second));
}

#[test]
fn a_tab_left_open_for_the_person_is_the_chats_and_no_run_begins_there_by_itself() {
    in_a_panel(|sidebar, _| {
        let mut tabs = browser_core::Tabs::default();
        let theirs = tabs.open("https://form.example/".into());
        let root = tabs.open("https://list.example/".into());
        let other = tabs.open("https://other.example/".into());
        sidebar.belongs.push(root);
        sidebar.take_back(vec![(PieceId { crew: 1, piece: 3 }, theirs)]);
        assert!(sidebar.claims(theirs) && !sidebar.claims(other));
        // The person is on another tab: the next run begins where the last one worked.
        assert_eq!(sidebar.run_tab(&tabs), Some(root));
        assert!(!sidebar.follow_tab(theirs));
        // On that tab, it is what they ask about.
        tabs.activate(theirs);
        assert_eq!(sidebar.run_tab(&tabs), Some(theirs));
    });
}
