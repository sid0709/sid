use super::*;

#[test]
fn research_tabs_return_to_the_original_page_without_touching_unrelated_tabs() {
    let mut tabs = Tabs::default();
    let unrelated = tabs.open("https://unrelated.example/".into());
    let root = tabs.open("https://workspace.example/draft".into());
    let mut run = RunTabs::new(root);

    let research = run.open(&mut tabs, root, "https://source.example/", false);
    assert_eq!(tabs.active().map(|tab| tab.id), Some(research));
    let views = run.list(&tabs, research, &[]);
    assert_eq!(views.len(), 3);
    assert_eq!(views[0].state, TabState::Waiting);
    assert_eq!(views[1].from, Some(1));
    // The person's other tab is listed too, after the run's, for the run to read or go to.
    assert_eq!(views[2].url, "https://unrelated.example/");
    assert_eq!(views[2].state, TabState::Left);
    assert_eq!(run.resolve(2), Some(research));
    assert!(run.leave(&mut tabs, research, Some(1), true).is_err());

    assert_eq!(
        run.leave(&mut tabs, research, None, true),
        Ok((research, root))
    );
    assert_eq!(tabs.active().map(|tab| tab.id), Some(root));
    assert_eq!(
        tabs.active().unwrap().address,
        "https://workspace.example/draft"
    );
    assert!(tabs.iter().any(|tab| tab.id == unrelated));
    assert!(!tabs.iter().any(|tab| tab.id == research));

    let background = run.open(&mut tabs, root, "https://another-source.example/", true);
    assert_eq!(tabs.active().map(|tab| tab.id), Some(root));
    assert_eq!(run.resolve(2), None);
    assert_eq!(run.resolve(3), Some(unrelated));
    assert_eq!(run.resolve(4), Some(background));
}

fn tab(tabs: &Tabs, id: TabId) -> &browser_core::Tab {
    tabs.iter().find(|tab| tab.id == id).unwrap()
}

#[test]
fn the_run_goes_to_a_tab_of_the_persons_works_in_a_group_and_gives_everything_back() {
    let mut tabs = Tabs::default();
    let theirs = tabs.open("https://mail.example/".into());
    assert!(tabs.group_tabs(&[theirs], "Mail", GroupColor::Red));
    let root = tabs.open("https://workspace.example/".into());
    let mut run = RunTabs::new(root);
    run.start_group(&mut tabs);
    assert_eq!(tab(&tabs, root).group.as_deref(), Some("Sid"));
    // A tab the run opens joins its group.
    let opened = run.open(&mut tabs, root, "https://source.example/", true);
    assert_eq!(tab(&tabs, opened).group.as_deref(), Some("Sid"));
    // The person's tab is listed with a number, and going to it makes it the run's.
    let listed = run.list(&tabs, root, &[]);
    let number = listed
        .iter()
        .find(|info| info.url == "https://mail.example/")
        .unwrap()
        .number;
    assert_eq!(run.resolve(number), Some(theirs));
    run.adopt(&mut tabs, theirs);
    assert!(run.contains(theirs));
    assert_eq!(tab(&tabs, theirs).group.as_deref(), Some("Sid"));
    // It is never closed by the run.
    assert!(run.leave(&mut tabs, root, Some(number), true).is_err());
    // At the end every tab is back in its own group, or in none.
    run.release_group(&mut tabs);
    assert_eq!(tab(&tabs, theirs).group.as_deref(), Some("Mail"));
    assert_eq!(tab(&tabs, theirs).group_color, GroupColor::Red);
    assert!(tab(&tabs, root).group.is_none());
    assert!(tab(&tabs, opened).group.is_none());
    // Its own tab that nothing was typed in closes; the person's stays.
    let closing = run.drain_temporary();
    assert!(closing.contains(&opened));
    assert!(!closing.contains(&theirs));
}

#[test]
fn ending_a_run_closes_its_unwritten_tabs_and_keeps_the_original_and_any_written_one() {
    let mut tabs = Tabs::default();
    let unrelated = tabs.open("https://unrelated.example/".into());
    let root = tabs.open("https://workspace.example/draft".into());
    let mut run = RunTabs::new(root);

    let source = run.open(&mut tabs, root, "https://source.example/", true);
    let draft = run.open(&mut tabs, root, "https://editor.example/new", true);
    let other = run.open(&mut tabs, root, "https://other.example/", true);
    run.mark_written(draft);
    run.mark_written(root);

    assert_eq!(run.root(), root);
    assert_eq!(run.drain_temporary(), vec![source, other]);
    assert!(run.contains(root));
    assert!(run.contains(draft));
    assert!(!run.contains(source));
    assert!(!run.contains(other));
    assert!(tabs.iter().any(|tab| tab.id == unrelated));
    assert!(tabs.iter().any(|tab| tab.id == draft));
    assert!(run.drain_temporary().is_empty());
}

#[test]
fn a_tab_the_run_opens_while_the_person_is_in_another_workspace_stays_in_its_own() {
    let mut tabs = Tabs::default();
    let root = tabs.open("https://workspace.example/".into());
    let mut run = RunTabs::new(root);
    run.start_group(&mut tabs);
    tabs.switch_workspace(1);
    let theirs = tabs.open("https://theirs.example/".into());
    for background in [true, false] {
        let opened = run.open(&mut tabs, root, "https://source.example/", background);
        let found = tab(&tabs, opened);
        assert_eq!((found.workspace, found.group.as_deref()), (0, Some("Sid")));
        assert_eq!(tabs.workspace(), 1);
        assert_eq!(tabs.active().map(|tab| tab.id), Some(theirs));
    }
}

fn a_run_in(tab: TabId) -> Run {
    use std::sync::{Arc, atomic::AtomicBool, mpsc};
    let (events, commands) = (mpsc::channel().1, mpsc::channel().0);
    let stopped = Arc::new(AtomicBool::new(false));
    Run::on(tab, events, commands, stopped, Default::default())
}

/// A sign-in: the site's page opens a window, which opens one more, tells the page what came of it and closes itself.
#[test]
fn a_run_goes_to_the_window_its_page_opened_and_back_when_it_closes_itself() {
    let mut tabs = Tabs::default();
    let site = tabs.open("https://shop.example/".into());
    let mut run = a_run_in(site);
    run.group_tabs(&mut tabs);
    let window = |tabs: &mut Tabs, opener: TabId, background: bool| {
        let id = tabs.reserve_id();
        assert!(tabs.adopt_popup(id, opener, "https://sign-in.example/".into(), background));
        id
    };
    // Only what the run itself just did on the page opens a window it goes to.
    assert!(!run.opened_window(site));
    run.last_input = Some(std::time::Instant::now());
    assert!(run.opened_window(site) && !run.opened_window(tabs.reserve_id()));

    let sign_in = window(&mut tabs, site, false);
    run.goes_to_window(sign_in, &mut tabs);
    assert_eq!(run.tab, sign_in);
    assert_eq!(tab(&tabs, sign_in).group.as_deref(), Some("Sid"));
    assert!(!run.opened_window(sign_in), "it did nothing there yet");
    let listed = run.tab_set.as_mut().unwrap().list(&tabs, sign_in, &[]);
    assert_eq!(
        (listed[0].state, listed[1].state, listed[1].from),
        (TabState::Waiting, TabState::Here, Some(1))
    );
    let code = window(&mut tabs, sign_in, false);
    run.goes_to_window(code, &mut tabs);
    for back in [sign_in, site] {
        let closed = run.tab;
        run.leaves_closed(closed, &mut tabs);
        tabs.close(closed);
        assert_eq!((run.tab, tabs.active().unwrap().id), (back, back));
    }

    // Out of sight it goes there and back with the person's page staying in front; and a tab that is not the one it is in
    // moves it nowhere.
    let theirs = tabs.open("https://news.example/".into());
    run.set_in_background(true);
    let sign_in = window(&mut tabs, site, true);
    run.goes_to_window(sign_in, &mut tabs);
    run.leaves_closed(theirs, &mut tabs);
    assert_eq!(run.tab, sign_in);
    run.leaves_closed(sign_in, &mut tabs);
    tabs.close(sign_in);
    assert_eq!((run.tab, tabs.active().unwrap().id), (site, theirs));
    // Its first tab is the person's to close: the run is over with it.
    run.leaves_closed(site, &mut tabs);
    assert_eq!(run.tab, site);
}
