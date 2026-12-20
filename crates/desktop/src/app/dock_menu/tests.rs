use super::*;

fn window(id: u64, kind: WindowProfile, title: &str) -> OpenWindow {
    OpenWindow {
        id,
        kind,
        title: title.to_owned(),
        web_app: false,
    }
}

fn profiles(names: &[(u64, &str)]) -> Vec<(u64, String)> {
    names
        .iter()
        .map(|(id, name)| (*id, (*name).to_owned()))
        .collect()
}

fn labels(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Line::Item { label, checked, .. } if *checked => format!("✓ {label}"),
            Line::Item { label, .. } => label.clone(),
            Line::Header(title) => format!("[{title}]"),
            Line::Separator => "---".to_owned(),
        })
        .collect()
}

#[test]
fn the_menu_lists_windows_then_profiles_then_new_windows_as_chrome_does() {
    let windows = [
        window(1, WindowProfile::Regular(0), "Claude Code"),
        window(2, WindowProfile::Regular(0), "User · Acorn Admin"),
    ];
    let lines = lines(
        &windows,
        Some(2),
        &profiles(&[(0, "Robin"), (3, "sid"), (1, "Bernard"), (2, "Stanley")]),
        true,
    );
    assert_eq!(
        labels(&lines),
        [
            "Claude Code",
            "✓ User · Acorn Admin",
            "---",
            "[Profiles]",
            "Bernard",
            "Robin",
            "sid",
            "Stanley",
            "---",
            "New Window",
            "New Incognito Window",
        ]
    );
}

#[test]
fn each_line_does_what_it_says() {
    let windows = [window(7, WindowProfile::Regular(0), "Inbox")];
    let lines = lines(&windows, None, &profiles(&[(0, "A"), (4, "B")]), true);
    let commands: Vec<_> = lines
        .iter()
        .filter_map(|line| match line {
            Line::Item { command, .. } => Some(*command),
            _ => None,
        })
        .collect();
    assert_eq!(
        commands,
        [
            Command::Window(7),
            Command::Profile(0),
            Command::Profile(4),
            Command::NewWindow,
            Command::NewIncognitoWindow,
        ]
    );
}

#[test]
fn one_profile_has_no_section_and_no_window_means_no_window_section() {
    let lines = lines(&[], None, &profiles(&[(0, "Robin")]), true);
    assert_eq!(labels(&lines), ["New Window", "New Incognito Window"]);
}

#[test]
fn a_policy_without_private_windows_offers_none() {
    let lines = lines(&[], None, &profiles(&[(0, "Robin")]), false);
    assert_eq!(labels(&lines), ["New Window"]);
}

#[test]
fn windows_of_two_profiles_say_whose_they_are() {
    let windows = [
        window(1, WindowProfile::Regular(0), "Mail"),
        window(2, WindowProfile::Regular(5), "Docs"),
        window(3, WindowProfile::Incognito(0), "Start Page"),
    ];
    let names = profiles(&[(0, "Robin"), (5, "Work")]);
    let lines = lines(&windows, Some(1), &names, true);
    assert_eq!(
        labels(&lines)[..3],
        ["✓ Mail — Robin", "Docs — Work", "Start Page — Incognito"]
    );
}

#[test]
fn windows_of_one_profile_go_by_their_title_alone() {
    let mut app = window(3, WindowProfile::Regular(5), "Calendar");
    app.web_app = true;
    let windows = [
        window(1, WindowProfile::Regular(0), "Mail"),
        window(2, WindowProfile::Guest, "News"),
        app,
        window(4, WindowProfile::Tor, "Onion"),
    ];
    let names = profiles(&[(0, "Robin"), (5, "Work")]);
    let lines = lines(&windows, None, &names, true);
    // A web app's window of another profile does not make the windows say whose they are.
    assert_eq!(
        labels(&lines)[..4],
        ["Mail", "News — Guest", "Calendar", "Onion — Tor"]
    );
}

#[test]
fn a_long_title_is_cut_with_an_ellipsis() {
    let long = "a".repeat(LONGEST_TITLE + 20);
    let cut = shortened(&long);
    assert_eq!(cut.chars().count(), LONGEST_TITLE);
    assert!(cut.ends_with('…'));
    assert_eq!(shortened("  Short  "), "Short");
    assert_eq!(
        shortened(&"b".repeat(LONGEST_TITLE)),
        "b".repeat(LONGEST_TITLE)
    );
}
