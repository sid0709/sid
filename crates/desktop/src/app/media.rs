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
/// that stops shows as paused. Other tabs that stop change nothing.
pub(crate) fn report(window: EntityId, tab: TabId, playing: bool, title: &str) {
    {
        let mut now_playing = lock(&NOW_PLAYING);
        let current = now_playing
            .as_ref()
            .is_some_and(|item| item.window == window && item.tab == tab);
        if !playing && !current {
            return;
        }
        *now_playing = Some(NowPlaying {
            window,
            tab,
            playing,
        });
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
