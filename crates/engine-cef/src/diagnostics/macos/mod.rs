//! What macOS says about Sid's windows, menus and Spaces, written to the log: AppKit's
//! notifications (`observe.rs`), and a look at every window, after each change and every few
//! seconds, for one that AppKit shows and that is in no Space (`windows.rs`, `spaces.rs`), which is
//! then brought back (`rescue.rs`).

mod observe;
mod rescue;
mod spaces;
pub(super) mod stack;
mod windows;

use std::{
    cell::Cell,
    thread::LocalKey,
    time::{Duration, Instant},
};

pub(super) use observe::{MENU_SINCE_MS, MENUS_OPEN};

/// How often the windows are looked at with no change said.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How often the time zone is read again.
const ZONE_EVERY: Duration = Duration::from_secs(60);

thread_local! {
    static LOOKED: Cell<Option<Instant>> = const { Cell::new(None) };
    static ZONE_READ: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Starts listening to AppKit. On the main thread, as the log opens.
pub(super) fn install() {
    stack::remember_main();
    observe::install();
}

/// On the main thread, after each run of the engine's work.
pub(super) fn tick() {
    let now = Instant::now();
    if due(&LOOKED, now, LOOK_EVERY) {
        windows::check("the regular look");
    }
    if due(&ZONE_READ, now, ZONE_EVERY) {
        super::clock::refresh();
    }
}

fn due(last: &'static LocalKey<Cell<Option<Instant>>>, now: Instant, every: Duration) -> bool {
    last.with(|last| match last.get() {
        Some(at) if now.duration_since(at) < every => false,
        _ => {
            last.set(Some(now));
            true
        }
    })
}

/// The screens with their Spaces, the app and every window. On the main thread.
pub(super) fn snapshot() -> Vec<String> {
    windows::snapshot()
}

/// The person clicked Sid in the Dock: a window of Sid's in no Space is brought back at once.
/// On the main thread.
pub(super) fn bring_back_now() {
    windows::check_asked("Sid's icon in the Dock was clicked");
}
