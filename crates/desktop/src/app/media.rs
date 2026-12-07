//! Media keys and the system's Now Playing item, for the tab that last started playing.
//!
//! The system calls the remote command handlers on its own schedule. They only queue the
//! command; the window that holds the Now Playing tab runs it on its next poll. The platform
//! modules under media/ show the item and receive the keys.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, Once, PoisonError},
    time::{Duration, Instant},
};

use browser_core::TabId;
use gpui::EntityId;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as os;

/// Commands nobody ran in this time are dropped, so a late window cannot replay them.
const COMMAND_LIFETIME: Duration = Duration::from_secs(2);
const MAX_COMMANDS: usize = 8;

/// What the system shows for the Now Playing item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaybackState {
    Playing,
    Paused,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaCommand {
    Play,
    Pause,
}

impl MediaCommand {
    /// The page script that runs the command. The verb is fixed; no page data goes into it.
    pub(crate) fn script(self) -> &'static str {
        match self {
            Self::Play => r#"globalThis.__sidMedia?.("play")"#,
            Self::Pause => r#"globalThis.__sidMedia?.("pause")"#,
        }
    }
}

/// The tab in Now Playing. Tab IDs are only unique within a window, so the window is kept too.
struct NowPlaying {
    window: EntityId,
    tab: TabId,
    playing: bool,
}

static NOW_PLAYING: Mutex<Option<NowPlaying>> = Mutex::new(None);
static COMMANDS: Mutex<VecDeque<(Instant, MediaCommand)>> = Mutex::new(VecDeque::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Records a tab's playback. A tab that starts playing takes Now Playing; the Now Playing tab
/// that pauses shows as paused. A tab that pauses while nothing is in Now Playing takes it
/// (its item went when the page changed its address and it says again what it has). Other tabs
/// that pause change nothing. Returns whether the system's item is to change.
fn note(window: EntityId, tab: TabId, playing: bool) -> bool {
    let mut now_playing = lock(&NOW_PLAYING);
    let current = now_playing
        .as_ref()
        .is_some_and(|item| item.window == window && item.tab == tab);
    if !playing && !current && now_playing.is_some() {
        return false;
    }
    *now_playing = Some(NowPlaying {
        window,
        tab,
        playing,
    });
    true
}

/// Takes the tab out of Now Playing, if it is the tab in it. Returns whether it was.
fn clear(window: EntityId, tab: TabId) -> bool {
    {
        let mut now_playing = lock(&NOW_PLAYING);
        if !now_playing
            .as_ref()
            .is_some_and(|item| item.window == window && item.tab == tab)
        {
            return false;
        }
        *now_playing = None;
    }
    lock(&COMMANDS).clear();
    true
}

/// Records the playback of a tab whose page has media: playing, or paused part way. A page with
/// none is `stop`ped instead.
pub(crate) fn report(window: EntityId, tab: TabId, playing: bool, title: &str) {
    if !note(window, tab, playing) {
        return;
    }
    install_commands();
    // The lock is released first, so a command handler the system calls from here cannot
    // deadlock on it.
    let state = if playing {
        PlaybackState::Playing
    } else {
        PlaybackState::Paused
    };
    os::publish(Some(title), state);
}

/// The tab's page has no media any more, or has changed to a page that has none: the tab leaves
/// Now Playing if it is the tab in it, and the system's item goes. Other tabs change nothing.
pub(crate) fn stop(window: EntityId, tab: TabId) {
    if clear(window, tab) {
        os::publish(None, PlaybackState::Stopped);
    }
}

/// The next media key command for this window's Now Playing tab, if it has one. `owns` says
/// whether a tab is still in this window: when the Now Playing tab has closed or moved away,
/// Now Playing is cleared.
pub(crate) fn take_command(
    window: EntityId,
    owns: impl Fn(TabId) -> bool,
) -> Option<(TabId, MediaCommand)> {
    let tab = {
        let mut now_playing = lock(&NOW_PLAYING);
        match now_playing.as_ref() {
            Some(item) if item.window != window => return None,
            Some(item) if owns(item.tab) => Some(item.tab),
            Some(_) => {
                *now_playing = None;
                drop(now_playing);
                lock(&COMMANDS).clear();
                os::publish(None, PlaybackState::Stopped);
                return None;
            }
            None => None,
        }
    };
    let mut commands = lock(&COMMANDS);
    let Some(tab) = tab else {
        commands.clear();
        return None;
    };
    while let Some((at, command)) = commands.pop_front() {
        if at.elapsed() < COMMAND_LIFETIME {
            return Some((tab, command));
        }
    }
    None
}

/// Queues a command from the system. `None` is the toggle key: it becomes play or pause by the
/// last reported state, so if Chromium also acts on the same key, both reach the same state
/// instead of undoing each other. Returns false when nothing is in Now Playing.
fn request(command: Option<MediaCommand>) -> bool {
    let Some(playing) = lock(&NOW_PLAYING).as_ref().map(|item| item.playing) else {
        return false;
    };
    let command = command.unwrap_or(if playing {
        MediaCommand::Pause
    } else {
        MediaCommand::Play
    });
    let mut commands = lock(&COMMANDS);
    if commands.len() >= MAX_COMMANDS {
        commands.pop_front();
    }
    commands.push_back((Instant::now(), command));
    true
}

fn install_commands() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| os::install(request));
}

#[cfg(test)]
mod tests {
    use browser_core::Tabs;

    use super::*;

    // One test: Now Playing is the process's, so tests of it cannot run side by side.
    #[test]
    fn now_playing_follows_the_tab_that_plays_and_goes_with_its_media() {
        let window = EntityId::from(7_000_001);
        let other_window = EntityId::from(7_000_002);
        let mut tabs = Tabs::default();
        let (first, second) = (tabs.open("a".into()), tabs.open("b".into()));
        *lock(&NOW_PLAYING) = None;

        // A tab that pauses while another holds Now Playing changes nothing.
        assert!(note(window, first, true));
        assert!(!note(window, second, false));
        assert!(
            lock(&NOW_PLAYING)
                .as_ref()
                .is_some_and(|item| item.tab == first)
        );
        // The one that holds it shows as paused, and still holds it.
        assert!(note(window, first, false));
        assert!(
            lock(&NOW_PLAYING)
                .as_ref()
                .is_some_and(|item| !item.playing)
        );
        // A tab that starts playing takes it, in this window or another.
        assert!(note(window, second, true));
        assert!(note(other_window, second, true));

        // Only the tab that holds Now Playing takes it out; the same id in another window or
        // another tab does not.
        assert!(!clear(window, second));
        assert!(!clear(other_window, first));
        assert!(clear(other_window, second));
        assert!(lock(&NOW_PLAYING).is_none());
        assert!(!clear(other_window, second));

        // With nothing in Now Playing, a tab with paused media takes it back: the item went
        // when the page changed its address inside the page, and the page said again what it
        // has.
        assert!(note(window, first, false));
        assert!(
            lock(&NOW_PLAYING)
                .as_ref()
                .is_some_and(|item| item.tab == first)
        );
        *lock(&NOW_PLAYING) = None;
    }
}
