//! The files that go with the person's next message. They stand over its words in the box, each as a small card, until the
//! message is sent or they are taken back. Both views have such a box. What comes into it is looked at here, in the
//! background, and what cannot be handed over is said under the cards.

use std::{
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use design_tokens::{Tokens, file::small, radius};
use gpui::{
    App, AppContext as _, Context, Div, Entity, EventEmitter, PathPromptOptions, SharedString,
    Stateful, Task, div, prelude::*, px,
};
use sid_harness::{
    mission::MadeFile,
    work::{Handed, Unfit},
};

use super::{
    Say, Says,
    look::{Sight, is_shown},
    pasted::picture,
    small::shown,
};
use crate::{assets::sf_icon_w, named::Named as _, theme::SfTheme, view::hint};

/// Asks the person which files, as the system's own window does: none when they close it.
type Chooser = Rc<dyn Fn(&mut App) -> Task<Option<Vec<PathBuf>>>>;
/// The files on the clipboard, as the system's file manager puts them there.
type Copied = fn() -> Vec<PathBuf>;

/// What tells the files of every box apart.
static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Tray {
    held: Vec<Held>,
    /// How many handfuls it looks at, which it shows once it knows what is in them.
    looking: usize,
    /// What was not taken in the last time, and why.
    unfit: Vec<(String, Unfit)>,
    chooser: Chooser,
    copied: Copied,
}

struct Held {
    key: u64,
    handed: Handed,
    file: MadeFile,
    /// It is on its way into the chat.
    going: bool,
}

/// The person pressed a picture here, to see it large.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub picture: Handed,
    pub name: String,
}

impl EventEmitter<Seen> for Tray {}

impl Default for Tray {
    fn default() -> Self {
        Self {
            held: Vec::new(),
            looking: 0,
            unfit: Vec::new(),
            chooser: Rc::new(system_chooser),
            copied: Vec::new,
        }
    }
}

impl Tray {
    /// Which files are on the clipboard, which a paste takes in.
    pub fn copied_by(&mut self, copied: Copied) {
        self.copied = copied;
    }

    /// Chooses files this way: a test has no window of the system's.
    #[doc(hidden)]
    pub fn chosen_by(
        &mut self,
        chooser: impl Fn(&mut App) -> Task<Option<Vec<PathBuf>>> + 'static,
    ) {
        self.chooser = Rc::new(chooser);
    }

    /// Whether files wait here for a message to go with.
    pub fn has_files(&self) -> bool {
        self.held.iter().any(|held| !held.going)
    }

    /// Whether a message must wait: files are being looked at, or those of the message before are on their way.
    pub fn is_busy(&self) -> bool {
        self.looking > 0 || self.held.iter().any(|held| held.going)
    }

    /// Takes these in, beside those there are. A file that is here already is not taken twice.
    pub fn take(&mut self, what: Vec<Handed>, cx: &mut Context<Self>) {
        if !what.is_empty() {
            self.look_at(move || what, cx);
        }
    }

    /// Takes in these files of the person's.
    pub fn take_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.take(paths.into_iter().map(Handed::File).collect(), cx);
    }

    /// Asks the person which files to take in.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        let chosen = (self.chooser.clone())(cx);
        cx.spawn(async move |tray, cx| {
            let Some(paths) = chosen.await else {
                return;
            };
            let _ = tray.update(cx, |tray, cx| tray.take_files(paths, cx));
        })
        .detach();
    }

    /// Takes in the files or the picture on the clipboard, a picture under this name. Whether there were any: words, and
    /// words a picture comes with, are for the field.
    pub fn paste(&mut self, name: String, cx: &mut Context<Self>) -> bool {
        let files = (self.copied)();
        if !files.is_empty() {
            self.take_files(files, cx);
            return true;
        }
        let Some(picture) = cx
            .read_from_clipboard()
            .and_then(|copied| picture(copied.into_entries(), name))
        else {
            return false;
        };
        self.look_at(move || vec![picture()], cx);
        true
    }

    /// Lets go of this one: the person takes it back.
    pub fn take_back(&mut self, key: u64, cx: &mut Context<Self>) {
        self.held.retain(|held| held.key != key || held.going);
        self.unfit.clear();
        cx.notify();
    }

    fn see(&self, key: u64, cx: &mut Context<Self>) {
        if let Some(held) = self.held.iter().find(|held| held.key == key) {
            cx.emit(Seen {
                picture: held.handed.clone(),
                name: held.file.name.clone(),
            });
        }
    }

    /// What goes with a message that is sent now. It stays here, on its way, until it is said whether it went.
    pub fn go(&mut self, cx: &mut Context<Self>) -> Vec<Handed> {
        self.unfit.clear();
        cx.notify();
        self.held
            .iter_mut()
            .map(|held| {
                held.going = true;
                held.handed.clone()
            })
            .collect()
    }

    /// What was on its way is in the chat.
    pub fn went(&mut self, cx: &mut Context<Self>) {
        self.held.retain(|held| !held.going);
        cx.notify();
    }

    /// Nothing of it went, and all of it waits here again. `why`: which one could not be taken, by its place in what `go`
    /// gave.
    pub fn came_back(&mut self, why: Option<(usize, Unfit)>, cx: &mut Context<Self>) {
        let mut going = self.held.iter_mut().filter(|held| held.going);
        if let Some((at, why)) = why
            && let Some(held) = going.nth(at)
        {
            self.unfit = vec![(held.file.name.clone(), why)];
        }
        for held in &mut self.held {
            held.going = false;
        }
        cx.notify();
    }

    /// The keys and the names of what is here, and what was not taken with why.
    #[cfg(test)]
    pub(super) fn listed(&self) -> (Vec<(u64, String)>, Vec<(String, Unfit)>) {
        let held = self.held.iter();
        let held = held.map(|held| (held.key, held.file.name.clone()));
        (held.collect(), self.unfit.clone())
    }

    /// Looks at what `what` gives, off the thread the windows are drawn on: a large archive takes a while.
    fn look_at(
        &mut self,
        what: impl FnOnce() -> Vec<Handed> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.unfit.clear();
        self.looking += 1;
        let seen = cx.background_spawn(async move {
            let seen = what().into_iter().map(|handed| {
                let file = MadeFile::seen(&handed);
                (handed, file)
            });
            seen.collect::<Vec<_>>()
        });
        cx.spawn(async move |tray, cx| {
            let seen = seen.await;
            let _ = tray.update(cx, |tray, cx| {
                tray.looking -= 1;
                tray.show(seen);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, seen: Vec<(Handed, Result<MadeFile, Unfit>)>) {
        for (handed, file) in seen {
            let known = |held: &Held| !held.going && held.handed == handed;
            match file {
                Ok(_) if self.held.iter().any(known) => {}
                Ok(file) => self.held.push(Held {
                    key: NEXT.fetch_add(1, Ordering::Relaxed),
                    handed,
                    file,
                    going: false,
                }),
                Err(why) => self.unfit.push((handed.name(), why)),
            }
        }
    }
}

/// The system's window for choosing files.
fn system_chooser(cx: &mut App) -> Task<Option<Vec<PathBuf>>> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    cx.spawn(async move |_| chosen.await.ok()?.ok()?)
}

/// What a box shows over its words: the files that go with them, and why others do not. None when there is neither. With
/// many files the cards scroll.
pub fn tray(tray: &Entity<Tray>, dark: bool, say: Say, cx: &App) -> Option<Stateful<Div>> {
    let Tray { held, unfit, .. } = tray.read(cx);
    if held.is_empty() && unfit.is_empty() {
        return None;
    }
    let t = Tokens::of(dark);
    let cards = held.iter().map(|held| {
        let sight = Sight::of_handed(&held.handed, &held.file, held.key);
        let card = shown(format!("file-{}", held.key), &held.file, sight, dark, say);
        let card = card.when(is_shown(&held.file.media), |card| {
            let (tray, key) = (tray.clone(), held.key);
            card.cursor_pointer()
                .hover(move |style| style.border_color(t.hairline_strong))
                .on_click(move |_, _, cx| {
                    // The box under it would take the keyboard.
                    cx.stop_propagation();
                    tray.update(cx, |tray, cx| tray.see(key, cx));
                })
        });
        if held.going {
            card.opacity(0.55)
        } else {
            card.child(back(tray, held.key, dark, say))
        }
    });
    let refused = unfit.iter().map(|(name, why)| {
        div()
            .w_full()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(t.error)
            .child(say(Says::Unfit(name, *why)))
    });
    Some(
        div()
            .id("files")
            .named(|| "files".into())
            .w_full()
            .max_h(small::MOST)
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap(small::BETWEEN)
            .children(cards)
            .children(refused),
    )
}

/// The button of a card that takes its file back.
fn back(tray: &Entity<Tray>, key: u64, dark: bool, say: Say) -> Stateful<Div> {
    let t = Tokens::of(dark);
    let tray = tray.clone();
    div()
        .id(SharedString::from(format!("file-{key}-back")))
        .named(move || format!("file-{key}-back"))
        .flex_none()
        .size(small::BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(f32::from(small::BUTTON)))
        .cursor_pointer()
        .hover(move |style| style.bg(t.hover_ghost))
        .child(sf_icon_w("x", 12., "2", t.ink_icon))
        .tooltip(hint(say(Says::TakeBack), SfTheme::new(dark, t.card)))
        .on_click(move |_, _, cx| {
            // A press on the box puts the keyboard in its field: this one is not for that.
            cx.stop_propagation();
            tray.update(cx, |tray, cx| tray.take_back(key, cx));
        })
}
