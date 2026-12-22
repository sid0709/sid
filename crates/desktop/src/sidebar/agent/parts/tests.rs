use std::{
    sync::{Arc, atomic::Ordering, mpsc},
    thread,
};

use sid_harness::{conduct::RunHost, mission::RunCommand};

use super::{
    super::{
        host::{Parts, TabHost},
        tabs::RunTabs,
    },
    *,
};
use crate::vault::Kit;

/// A run on a tab of its own, beside another tab of the person's, with what its thread hears and says.
fn a_run(tabs: &mut Tabs) -> (Run, Sender<Event>, Receiver<RunCommand>) {
    tabs.open("https://mail.example/".into());
    let tab = tabs.open("https://list.example/".into());
    let (events, heard) = mpsc::channel();
    let (commands, told) = mpsc::channel();
    let mut run = Run::on(tab, heard, commands, Arc::default(), Hand::default());
    run.group_tabs(tabs);
    (run, events, told)
}

fn piece(piece: u32) -> PieceId {
    PieceId { crew: 1, piece }
}

/// What the thread of a part has of it.
struct Thread {
    events: Sender<Event>,
    opened: Receiver<bool>,
    stopped: Arc<AtomicBool>,
    hand: Hand,
}

fn a_part(number: u32) -> (NewPart, Thread) {
    let ((events, asked), (opened, answer)) = (mpsc::channel(), mpsc::channel());
    let (hand, stopped) = (Hand::default(), Arc::new(AtomicBool::new(false)));
    let part = NewPart {
        piece: piece(number),
        events: asked,
        hand: hand.clone(),
        stopped: stopped.clone(),
        opened,
    };
    let thread = Thread {
        events,
        opened: answer,
        stopped,
        hand,
    };
    (part, thread)
}

fn begin(run: &mut Run, tabs: &mut Tabs, number: u32) -> (TabId, Thread) {
    let (part, thread) = a_part(number);
    let tab = run
        .begin_part(part, true, tabs)
        .expect("a tab for the part");
    assert_eq!(thread.opened.try_recv(), Ok(true));
    (tab, thread)
}

fn end(run: &mut Run, tabs: &mut Tabs, at: usize, left: Left) -> Vec<TabId> {
    let part = run.parts.remove(at);
    run.take_tabs(part, left, tabs)
}

fn is_open(tabs: &Tabs, id: TabId) -> bool {
    tabs.iter().any(|tab| tab.id == id)
}

#[test]
fn parts_begin_side_by_side_behind_the_tab_in_front_each_told_of_its_own_tabs_alone() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let root = run.tab;
    let (first, _one) = begin(&mut run, &mut tabs, 1);
    let (second, _two) = begin(&mut run, &mut tabs, 2);

    assert_eq!(tabs.active().unwrap().id, root);
    let order: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(order[1..], [root, first, second]);
    for id in [root, first, second] {
        let tab = tabs.iter().find(|tab| tab.id == id).unwrap();
        assert_eq!(tab.group.as_deref(), Some("Sid"));
    }
    // The window keeps all their pages painting, and takes all their tabs for the run's.
    assert_eq!(run.pages().collect::<Vec<_>>(), [root, first, second]);
    assert!([root, first, second].iter().all(|id| run.owns(*id)));
    // What a page gave the browser is for the one that works in its tab.
    assert!(run.works_in(root) && !run.works_in(first));

    // The run reads the person's other tab, and not the ones its parts work in; a part has only its own.
    let taken = run.tabs_of_parts();
    let listed = |set: &mut RunTabs, current| -> Vec<String> {
        let list = set.list(&tabs, current, &taken);
        list.into_iter().map(|tab| tab.url).collect()
    };
    let own = listed(run.tab_set.as_mut().unwrap(), root);
    assert_eq!(own, ["https://list.example/", "https://mail.example/"]);
    let part = &mut run.parts[0].run;
    assert_eq!(listed(part.tab_set.as_mut().unwrap(), first), [NEW_TAB]);
}

#[test]
fn the_tabs_of_a_part_go_with_it_unless_the_person_has_something_to_do_there() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let root = run.tab;
    let typed = |run: &mut Run, at: usize| {
        let part = &mut run.parts[at].run;
        let tab = part.tab;
        part.tab_set.as_mut().unwrap().mark_written(tab);
    };

    // Done: its tab closes, whatever was typed there.
    let (done, _done) = begin(&mut run, &mut tabs, 1);
    typed(&mut run, 0);
    assert_eq!(end(&mut run, &mut tabs, 0, Left::Closed), [done]);
    assert!(!is_open(&tabs, done) && !run.owns(done));

    // It needs the person: the tab it was in stays, the run's and in its group.
    let (theirs, _theirs) = begin(&mut run, &mut tabs, 2);
    assert!(end(&mut run, &mut tabs, 0, Left::ForThem).is_empty());
    assert!(is_open(&tabs, theirs) && run.owns(theirs));
    assert_eq!(run.kept, [(piece(2), theirs)]);
    assert!(!run.pages().any(|id| id == theirs));

    // Stopped on its way: what was typed into stays, what was only read closes.
    let (written, _written) = begin(&mut run, &mut tabs, 3);
    typed(&mut run, 0);
    let (read, _read) = begin(&mut run, &mut tabs, 4);
    assert_eq!(end(&mut run, &mut tabs, 1, Left::Stopped), [read]);
    assert!(end(&mut run, &mut tabs, 0, Left::Stopped).is_empty());
    assert!(is_open(&tabs, written));

    // The one the person looks at is not closed under their eyes.
    let (seen, _seen) = begin(&mut run, &mut tabs, 5);
    tabs.activate(seen);
    assert!(end(&mut run, &mut tabs, 0, Left::Closed).is_empty());
    assert_eq!(tabs.active().unwrap().id, seen);
    assert!(is_open(&tabs, root));
    let kept: Vec<_> = run.kept.iter().map(|(_, tab)| *tab).collect();
    assert_eq!(kept, [theirs, written, seen]);
}

#[test]
fn a_part_whose_tab_was_closed_is_stopped_alone() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let (closed, one) = begin(&mut run, &mut tabs, 1);
    let (_, two) = begin(&mut run, &mut tabs, 2);
    assert!(matches!(run.parts[0].hear(&tabs), Heard::Nothing));
    tabs.detach(closed);
    assert!(matches!(
        run.parts[0].hear(&tabs),
        Heard::Over(Left::Closed)
    ));
    end(&mut run, &mut tabs, 0, Left::Closed);
    assert!(one.stopped.load(Ordering::Acquire));
    assert!(!two.stopped.load(Ordering::Acquire));
    assert!(!run.cancelled.load(Ordering::Acquire));
    // With the run, all are stopped.
    drop(run);
    assert!(two.stopped.load(Ordering::Acquire));
}

#[test]
fn a_part_says_how_its_tab_is_left_and_one_that_breaks_off_leaves_none() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let (_, kept) = begin(&mut run, &mut tabs, 1);
    let (_, broken) = begin(&mut run, &mut tabs, 2);
    let (_, quiet) = begin(&mut run, &mut tabs, 3);
    kept.events.send(Event::Observed).unwrap();
    kept.events.send(Event::Over(true)).unwrap();
    drop(broken.events);
    assert!(matches!(
        run.parts[0].hear(&tabs),
        Heard::Asks(Event::Observed)
    ));
    assert!(matches!(
        run.parts[0].hear(&tabs),
        Heard::Over(Left::ForThem)
    ));
    assert!(matches!(
        run.parts[1].hear(&tabs),
        Heard::Over(Left::Closed)
    ));
    // One that said it as the run stopped is left as it said, not as one stopped on its way.
    kept.events.send(Event::Observed).unwrap();
    kept.events.send(Event::Over(true)).unwrap();
    assert_eq!(run.parts[0].stopped(), Left::ForThem);
    quiet.events.send(Event::Observed).unwrap();
    assert_eq!(run.parts[2].stopped(), Left::Stopped);
}

#[test]
fn the_person_takes_all_the_tabs_of_a_task_at_once_also_of_a_part_that_begins_meanwhile() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let (_, one) = begin(&mut run, &mut tabs, 1);
    run.take();
    let (_, two) = begin(&mut run, &mut tabs, 2);
    assert!(run.hand.is_held() && one.hand.is_held() && two.hand.is_held());
    run.give_back();
    assert!(!run.hand.is_held() && !one.hand.is_held() && !two.hand.is_held());
}

#[test]
fn a_part_nobody_waits_for_any_more_gets_no_tab() {
    let mut tabs = Tabs::default();
    let (mut run, _events, _told) = a_run(&mut tabs);
    let before = tabs.iter().count();
    let (part, thread) = a_part(1);
    drop(thread.opened);
    assert_eq!(run.begin_part(part, true, &mut tabs), None);
    assert_eq!(tabs.iter().count(), before);
    // Nor while the computer has no room for one more, nor in a run that has no tabs of its own to give.
    for (number, has_room) in [(2, false), (3, true)] {
        let (part, thread) = a_part(number);
        assert_eq!(run.begin_part(part, has_room, &mut tabs), None);
        assert_eq!(thread.opened.try_recv(), Ok(false));
        assert_eq!(tabs.iter().count(), before);
        run.tab_set = None;
    }
}

/// The run's thread asks the window for a tab, and what it gets for the part has a channel, a stop and a hand of its own.
#[test]
fn the_host_gives_a_part_a_tab_that_is_stopped_and_left_by_itself() {
    let (events, window) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let host = TabHost {
        events,
        cancelled: stop.clone(),
        kit: Kit::default(),
        view: "sidebar",
        gate: None,
        hand: None,
        parts: Some(Parts {
            store: None,
            carried: 3,
        }),
        looked_at: true,
    };
    assert_eq!(host.carries(), 3);
    let answers = thread::spawn(move || {
        let mut begun = Vec::new();
        for opens in [true, false] {
            let Ok(Event::Beside(part)) = window.recv() else {
                panic!("a tab is asked for")
            };
            part.opened.send(opens).unwrap();
            begun.push(part);
        }
        begun
    });
    let beside = host.beside(piece(1), "The first").expect("a tab");
    // No tab could be opened for the second.
    assert!(host.beside(piece(2), "The second").is_none());
    let begun = answers.join().unwrap();
    assert_eq!(begun[0].piece, piece(1));
    // It gives out no parts itself.
    assert_eq!(beside.host.carries(), 0);
    assert!(beside.host.beside(piece(3), "").is_none());

    let (browser, own) = (beside.host.browser(true, false), host.browser(true, false));
    assert!(browser.check().is_ok());
    begun[0].stopped.store(true, Ordering::Release);
    assert!(browser.check().is_err() && own.check().is_ok());
    beside.host.over(true);
    assert!(matches!(begun[0].events.try_recv(), Ok(Event::Over(true))));
}
