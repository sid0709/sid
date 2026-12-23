//! Files on their way into a chat with the person's words, in a view that plays the window: they go together or not at all.

use std::path::PathBuf;

use gpui::{Entity, IntoElement, Render, TestAppContext, VisualTestContext, div};
use sid_harness::mission::Change;

use super::{super::handing::*, *};
use crate::sidebar::entry::tests::finished;
use sid_harness::work::{Handed, Unfit};

/// A window with a panel. It takes what is said as the window does, unless the test has it refuse.
struct Browser {
    sidebar: Sidebar,
    refuses: bool,
    said: Vec<String>,
    went: Vec<Result<(), Back>>,
}

impl Render for Browser {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
    }
}

/// As the browser's window finds a chat (`with_chat`).
impl HasChats for Browser {
    fn in_chat<R>(&mut self, chat: u64, f: impl FnOnce(&mut Sidebar) -> R) -> Option<R> {
        if self.sidebar.serial() == chat {
            return Some(f(&mut self.sidebar));
        }
        let at = self.sidebar.parked_index(chat)?;
        self.sidebar.swap_parked(at);
        let done = f(&mut self.sidebar);
        self.sidebar.swap_parked(at);
        Some(done)
    }
}

/// Records and shows a change, with the files that go with it before it, as `keep_change` does.
fn keep(sidebar: &mut Sidebar, change: Change, cx: &mut App) {
    let given = sidebar.given_with(&change);
    for change in given.into_iter().chain([change]) {
        let mission = sidebar.mission.clone();
        let event = sidebar.missions.record(&mission, change);
        sidebar.show(&event.expect("the chat has a mission").change, cx);
    }
}

struct Panel<'a> {
    view: Entity<Browser>,
    cx: &'a mut VisualTestContext,
    home: tempfile::TempDir,
}

impl<'a> Panel<'a> {
    fn new(app: &'a mut TestAppContext) -> Self {
        let home = tempfile::tempdir().unwrap();
        let chats = home.path().join("agent-chats");
        let (view, cx) = app.add_window_view(|_, cx| {
            let mut sidebar = Sidebar::new(cx);
            sidebar.keep_in(Some(chats));
            Browser {
                sidebar,
                refuses: false,
                said: Vec::new(),
                went: Vec::new(),
            }
        });
        Self { view, cx, home }
    }

    /// A file of the person's.
    fn file(&self, name: &str, words: &str) -> Handed {
        let path = self.home.path().join(name);
        fs::write(&path, words).unwrap();
        Handed::File(path)
    }

    fn chat(&mut self) -> u64 {
        self.panel(|sidebar, _| sidebar.serial())
    }

    fn panel<R>(&mut self, act: impl FnOnce(&mut Sidebar, &mut App) -> R) -> R {
        self.view
            .update(self.cx, |view, cx| act(&mut view.sidebar, cx))
    }

    /// The person sends `words` with `files` to chat `chat`. What is copied is not yet there.
    fn sends(&mut self, chat: u64, words: &str, files: Vec<Handed>) {
        let words = words.to_owned();
        self.view.update_in(self.cx, |view, window, cx| {
            let message = Message { chat, words, files };
            let say =
                move |view: &mut Browser, words: String, _: &mut _, cx: &mut gpui::Context<_>| {
                    view.said.push(words.clone());
                    if view.refuses {
                        return false;
                    }
                    let change = Change::Begun { goal: words };
                    view.in_chat(chat, |sidebar| keep(sidebar, change, cx))
                        .is_some()
                };
            send(view, message, window, cx, say, |view, went, _, _| {
                view.went.push(went)
            });
        });
    }

    /// What was said, and how each message went, once everything on its way is there.
    fn came(&mut self) -> (Vec<String>, Vec<Result<(), Back>>) {
        self.cx.run_until_parked();
        let read = |view: &Browser, _: &App| (view.said.clone(), view.went.clone());
        self.view.read_with(self.cx, read)
    }

    /// The files in the folders of the chats.
    fn kept(&self) -> Vec<String> {
        let chats = self.home.path().join("agent-chats");
        let folders = names(&chats).into_iter().map(|name| chats.join(name));
        let files = folders
            .filter(|path| path.is_dir())
            .flat_map(|folder| names(&folder));
        files.filter(|name| name != ".files.json").collect()
    }
}

/// The record in a few words.
fn record(sidebar: &Sidebar) -> Vec<String> {
    let line = |entry: &Entry| match entry {
        Entry::Given { files, alone } => {
            format!(
                "given {}{}",
                saved::names(files),
                if *alone { " alone" } else { "" }
            )
        }
        Entry::User(text) => format!("said {text}"),
        Entry::NeedsKey { task } => format!("waits {task}"),
        entry => format!("{:?}", entry.line()),
    };
    sidebar.transcript.iter().map(line).collect()
}

#[test]
fn files_go_with_the_words_and_stand_before_them() {
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (chat, notes) = (panel.chat(), panel.file("notes.txt", "a, b and c"));
    let picture = Handed::Bytes {
        name: "Pasted picture.png".into(),
        bytes: b"\x89PNG\r\n\x1a\n...".as_slice().into(),
    };
    panel.sends(chat, "Read the notes", vec![notes, picture]);
    // On its way the chat has nothing of it, and is not one that can be let go.
    panel.panel(|sidebar, _| {
        assert!(sidebar.transcript.is_empty() && !sidebar.is_blank());
    });
    assert_eq!(panel.came(), (vec!["Read the notes".into()], vec![Ok(())]));
    let both = ["Pasted picture.png", "notes.txt"];
    assert_eq!(panel.kept(), both);
    assert_eq!(
        names(panel.home.path()),
        ["agent-chats", "notes.txt"],
        "the person's own file stays"
    );
    panel.panel(|sidebar, cx| {
        assert_eq!(
            record(sidebar),
            ["given notes.txt, Pasted picture.png", "said Read the notes"]
        );
        assert_eq!(sidebar.chat.handed_over().len(), 2, "a run is told of them");
        assert!(!sidebar.handing.is_on());
        // The files are where the cards say.
        let Entry::Given { files, .. } = &sidebar.transcript[0] else {
            panic!("the files come first");
        };
        assert!(files.iter().all(|file| file.path.is_file()));
        // They went with those words, and with none after them.
        keep(sidebar, finished("Done."), cx);
        keep(
            sidebar,
            Change::Begun {
                goal: "And now?".into(),
            },
            cx,
        );
        assert_eq!(record(sidebar).last().unwrap(), "said And now?");
        assert_eq!(
            record(sidebar)
                .iter()
                .filter(|line| line.starts_with("given"))
                .count(),
            1
        );
    });
}

#[test]
fn files_alone_are_said_by_their_names() {
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (chat, one, two) = (
        panel.chat(),
        panel.file("a.txt", "a"),
        panel.file("b.txt", "b"),
    );
    panel.sends(chat, "", vec![one, two]);
    assert_eq!(panel.came(), (vec!["a.txt, b.txt".into()], vec![Ok(())]));
    panel.panel(|sidebar, cx| {
        assert_eq!(
            record(sidebar),
            ["given a.txt, b.txt alone", "said a.txt, b.txt"]
        );
        // Their cards say it: the words are not drawn.
        assert!(sidebar.said_by_files(1) && !sidebar.said_by_files(0));
        keep(
            sidebar,
            Change::Said {
                text: "Go on".into(),
            },
            cx,
        );
        assert!(!sidebar.said_by_files(2));
    });
}

#[test]
fn a_message_that_does_not_go_leaves_nothing_in_the_chat() {
    // One of its files went meanwhile: it is said which.
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (chat, one) = (panel.chat(), panel.file("a.txt", "a"));
    let gone = Handed::File(PathBuf::from("/nowhere/b.txt"));
    panel.sends(chat, "Read both", vec![one, gone]);
    let (said, went) = panel.came();
    assert_eq!(
        (said, went),
        (vec![], vec![Err(Back::Unfit(1, Unfit::Gone))])
    );
    assert_eq!(Back::Unfit(1, Unfit::Gone).unfit(), Some((1, Unfit::Gone)));
    assert_eq!(panel.kept(), Vec::<String>::new());
    panel.panel(|sidebar, _| assert!(sidebar.is_blank()));

    // Sid did not take the words.
    let one = panel.file("a.txt", "a");
    panel.view.update(panel.cx, |view, _| view.refuses = true);
    panel.sends(chat, "Read it", vec![one]);
    let (said, went) = panel.came();
    assert_eq!(
        (said, went.last().unwrap()),
        (vec!["Read it".into()], &Err(Back::Refused))
    );
    assert_eq!(Back::Refused.unfit(), None);
    assert_eq!(panel.kept(), Vec::<String>::new());
    // Nor does it go with the next words.
    panel.panel(|sidebar, cx| {
        assert!(sidebar.chat.handed_over().is_empty());
        keep(
            sidebar,
            Change::Begun {
                goal: "Without them".into(),
            },
            cx,
        );
        assert_eq!(record(sidebar), ["said Without them"]);
    });
}

#[test]
fn a_message_is_called_off_with_what_it_was_for() {
    type Act = fn(&mut Sidebar);
    let acts: [(&str, Act); 3] = [
        ("the run it was for was stopped", |sidebar| {
            sidebar.handing.call_off()
        }),
        ("the chat began anew", |sidebar| sidebar.new_chat()),
        ("the chat went", |sidebar| {
            // As a chat goes whose tab closes: another is on screen, with a number of its own.
            let (one, two) = (tab(), tab());
            sidebar.follow_tab(one);
            sidebar.follow_tab(two);
            sidebar.parked.clear();
        }),
    ];
    for (what, act) in acts {
        let mut app = TestAppContext::single();
        let mut panel = Panel::new(&mut app);
        let (chat, one) = (panel.chat(), panel.file("a.txt", "a"));
        panel.sends(chat, "Read it", vec![one]);
        panel.panel(|sidebar, _| act(sidebar));
        assert_eq!(panel.came(), (vec![], vec![Err(Back::CalledOff)]), "{what}");
        assert_eq!(panel.kept(), Vec::<String>::new(), "{what}");
        panel.panel(|sidebar, _| {
            assert!(
                sidebar.transcript.is_empty() && sidebar.chat.handed_over().is_empty(),
                "{what}"
            );
        });
    }
}

fn tab() -> browser_core::TabId {
    thread_local! {
        static TABS: std::cell::RefCell<browser_core::Tabs> = Default::default();
    }
    TABS.with(|tabs| tabs.borrow_mut().reserve_id())
}

#[test]
fn the_person_can_go_to_another_tab_while_the_files_are_on_their_way() {
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (here, there) = (tab(), tab());
    panel.panel(|sidebar, _| sidebar.follow_tab(here));
    let (chat, one) = (panel.chat(), panel.file("a.txt", "a"));
    panel.sends(chat, "Read it", vec![one]);
    let other = panel.panel(|sidebar, _| {
        sidebar.follow_tab(there);
        sidebar.serial()
    });
    assert_ne!(other, chat);
    assert_eq!(panel.came(), (vec!["Read it".into()], vec![Ok(())]));
    panel.panel(|sidebar, _| {
        assert!(
            sidebar.transcript.is_empty(),
            "nothing is said in the chat they went to"
        );
        assert!(!sidebar.handing.is_on());
        sidebar.follow_tab(here);
        assert_eq!(record(sidebar), ["given a.txt", "said Read it"]);
    });
}

#[test]
fn a_task_that_waits_for_a_key_keeps_its_files_until_it_begins() {
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (chat, one) = (panel.chat(), panel.file("a.txt", "a"));
    let words = "Read it".to_owned();
    panel.view.update_in(panel.cx, |view, window, cx| {
        let message = Message {
            chat,
            words,
            files: vec![one],
        };
        let say = |view: &mut Browser, words: String, _: &mut _, _: &mut gpui::Context<_>| {
            view.sidebar.wait_for_key(words);
            true
        };
        send(view, message, window, cx, say, |view, went, _, _| {
            view.went.push(went)
        });
    });
    assert_eq!(panel.came().1, [Ok(())]);
    panel.panel(|sidebar, cx| {
        let waits = ["given a.txt", "said Read it", "waits Read it"];
        assert_eq!(record(sidebar), waits);
        // It begins once there is a key: its files go with it, and with nothing after it.
        keep(
            sidebar,
            Change::Begun {
                goal: "Read it".into(),
            },
            cx,
        );
        assert_eq!(record(sidebar)[3..], ["given a.txt", "said Read it"]);
        keep(
            sidebar,
            Change::Said {
                text: "Quickly".into(),
            },
            cx,
        );
        assert_eq!(record(sidebar)[5..], ["said Quickly"]);
    });
}

#[test]
fn an_answer_takes_files_and_what_the_person_did_not_say_does_not() {
    let mut app = TestAppContext::single();
    let mut panel = Panel::new(&mut app);
    let (chat, one) = (panel.chat(), panel.file("a.txt", "a"));
    panel.panel(|sidebar, _| {
        let (_, files) = sidebar.expect_files().unwrap();
        let taken = files.take(&[one]).unwrap();
        let taken: Vec<_> = taken.iter().map(|one| one.file.clone()).collect();
        sidebar.hand_over(&taken);
        let step = Change::Step {
            text: "Opening the list".into(),
        };
        assert_eq!(sidebar.given_with(&step), None);
        let answer = Change::Answered {
            ask: sid_harness::mission::AskId {
                leg: 1,
                id: "q1".into(),
            },
            said: "This one".into(),
            card: "This one".into(),
        };
        assert!(matches!(
            sidebar.given_with(&answer),
            Some(Change::Given { files, alone: false }) if files.len() == 1
        ));
        assert_eq!(sidebar.given_with(&answer), None);
    });
    assert_eq!(panel.chat(), chat);
}
