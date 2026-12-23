//! Files that go with what the person says. The chat gets copies of its own first, away from the thread the windows are
//! drawn on, since a large file takes a while, and the words wait for them. A message goes with every file it names or not
//! at all, and what did not go is back in the box it was written in.

use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{AppContext as _, Context, Window};
use sid_harness::{
    mission::Change,
    work::{self, Handed, Unfit, WorkFile, Workspace},
};

use super::super::{Entry, Sidebar};
use crate::window::BrowserWindow;

/// What tells the messages with files of every window apart.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The files on their way into a chat, and those it has that no words went with yet.
#[derive(Default)]
pub(in crate::sidebar) struct Handing {
    /// The messages whose files are being copied, by their numbers.
    coming: Vec<u64>,
    /// The files that go with what the person says next here.
    handed: Vec<WorkFile>,
}

impl Handing {
    /// Whether a message waits for its files.
    pub(in crate::sidebar) fn is_on(&self) -> bool {
        !self.coming.is_empty()
    }

    /// No message that waits is said any more: the person stopped the run it was for.
    pub(in crate::sidebar) fn call_off(&mut self) {
        self.coming.clear();
    }
}

/// A message on its way into the chat numbered `chat`.
pub(in crate::sidebar) struct Message {
    pub(in crate::sidebar) chat: u64,
    /// The person's own, which may be none.
    pub(in crate::sidebar) words: String,
    pub(in crate::sidebar) files: Vec<Handed>,
}

/// Why a message with files did not go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::sidebar) enum Back {
    /// This one of its files cannot be taken in, for this reason.
    Unfit(usize, Unfit),
    /// Its chat went, or the person stopped the run or began the chat anew before the files were in.
    CalledOff,
    /// Sid did not take the words, and the view says why.
    Refused,
}

impl Back {
    /// The file that is to blame, by its place in the message, and why.
    pub(in crate::sidebar) fn unfit(self) -> Option<(usize, Unfit)> {
        match self {
            Self::Unfit(at, why) => Some((at, why)),
            Self::CalledOff | Self::Refused => None,
        }
    }
}

impl Sidebar {
    /// A message with files is on its way into the chat on screen: its number, and where the chat's files are.
    pub(super) fn expect_files(&mut self) -> Option<(u64, Workspace)> {
        self.keep_files();
        let files = self.chat.workspace()?;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        self.handing.coming.push(number);
        Some((number, files))
    }

    /// Whether the chat on screen still waits for message `number`, which it does no more.
    fn take_expected(&mut self, number: u64) -> bool {
        let before = self.handing.coming.len();
        self.handing.coming.retain(|known| *known != number);
        self.handing.coming.len() < before
    }

    /// The files go with what the person says next in the chat on screen.
    pub(super) fn hand_over(&mut self, files: &[WorkFile]) {
        self.chat.hand_over(files);
        self.handing.handed.extend_from_slice(files);
    }

    /// They do not: nothing was said.
    fn withdraw(&mut self, files: &[WorkFile]) {
        self.chat.withdraw(files);
        let handed = &mut self.handing.handed;
        handed.retain(|held| !files.iter().any(|file| file.name == held.name));
    }

    /// What is handed over with the person's words of `change`, as the change that comes right before it. They go with
    /// these words, and with none after them.
    pub(in crate::sidebar) fn given_with(&mut self, change: &Change) -> Option<Change> {
        let said = match change {
            Change::Begun { goal } => goal,
            Change::Said { text } => text,
            Change::Answered { said, .. } => said,
            _ => return None,
        };
        let given = self.given(said);
        self.handing.handed.clear();
        given
    }

    fn given(&self, said: &str) -> Option<Change> {
        Change::given(&self.handing.handed, &self.chat.workspace()?, said)
    }

    /// The task waits in the chat for a model key, with its files, which go with it once it begins.
    pub(in crate::sidebar) fn wait_for_key(&mut self, task: String) {
        if let Some(Change::Given { files, alone }) = self.given(&task) {
            self.append(Entry::Given { files, alone });
        }
        self.append(Entry::User(task.clone()));
        self.append(Entry::NeedsKey { task });
    }
}

/// A view with chats in it: the browser's window.
pub(in crate::sidebar) trait HasChats: Sized + 'static {
    /// Runs `f` with the chat numbered `chat` on screen. Nothing when that chat is gone.
    fn in_chat<R>(&mut self, chat: u64, f: impl FnOnce(&mut Sidebar) -> R) -> Option<R>;
}

impl HasChats for BrowserWindow {
    fn in_chat<R>(&mut self, chat: u64, f: impl FnOnce(&mut Sidebar) -> R) -> Option<R> {
        self.with_chat(chat, |browser| f(&mut browser.sidebar))
    }
}

/// Copies the files of `message` into its chat, and then says its words there by `say`, or the names of the files when it has
/// none. `say` tells whether Sid took them. `done` hears how it went once it is over: nothing of a message that did not go
/// stays in the chat.
pub(in crate::sidebar) fn send<V: HasChats>(
    view: &mut V,
    message: Message,
    window: &mut Window,
    cx: &mut Context<V>,
    say: impl FnOnce(&mut V, String, &mut Window, &mut Context<V>) -> bool + 'static,
    done: impl FnOnce(&mut V, Result<(), Back>, &mut Window, &mut Context<V>) + 'static,
) {
    let Message { chat, words, files } = message;
    let (number, workspace) = match view.in_chat(chat, Sidebar::expect_files) {
        Some(Some(expected)) => expected,
        // A chat that has no place for files.
        Some(None) => return done(view, Err(Back::Unfit(0, Unfit::Unkept)), window, cx),
        None => return done(view, Err(Back::CalledOff), window, cx),
    };
    let into = workspace.clone();
    let taking = cx.background_spawn(async move { into.take(&files) });
    cx.spawn_in(window, async move |view, cx| {
        let taken = taking.await;
        let _ = view.update_in(cx, |view, window, cx| {
            let wanted = view.in_chat(chat, |sidebar| sidebar.take_expected(number));
            let taken = match taken {
                Ok(taken) => taken,
                Err((at, why)) => return done(view, Err(Back::Unfit(at, why)), window, cx),
            };
            let back = if wanted == Some(true) {
                let files: Vec<WorkFile> = taken.iter().map(|one| one.file.clone()).collect();
                view.in_chat(chat, |sidebar| sidebar.hand_over(&files));
                let words = if words.is_empty() {
                    work::named(&files)
                } else {
                    words
                };
                if say(view, words, window, cx) {
                    return done(view, Ok(()), window, cx);
                }
                view.in_chat(chat, |sidebar| sidebar.withdraw(&files));
                Back::Refused
            } else {
                Back::CalledOff
            };
            workspace.put_back(&taken);
            done(view, Err(back), window, cx);
        });
    })
    .detach();
}
