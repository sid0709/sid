//! Media keys and the macOS Now Playing widget, for the tab that last started playing.
//!
//! The system calls the remote command handlers on its own schedule. They only queue the
//! command; the window that holds the Now Playing tab runs it on its next poll.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, Once, PoisonError},
    time::{Duration, Instant},
};

use block::ConcreteBlock;
use browser_core::TabId;
use cocoa::{
    base::{YES, id, nil},
    foundation::NSString,
};
use gpui::EntityId;
use objc::{class, msg_send, runtime::Class, sel, sel_impl};

#[link(name = "MediaPlayer", kind = "framework")]
unsafe extern "C" {
    static MPMediaItemPropertyTitle: id;
    static MPNowPlayingInfoPropertyPlaybackRate: id;
}

/// Commands nobody ran in this time are dropped, so a late window cannot replay them.
const COMMAND_LIFETIME: Duration = Duration::from_secs(2);
const MAX_COMMANDS: usize = 8;
/// MPRemoteCommandHandlerStatus values.
const HANDLED: isize = 0;
const NOTHING_PLAYING: isize = 120;
/// MPNowPlayingPlaybackState values.
const PLAYING: usize = 1;
const PAUSED: usize = 2;
const STOPPED: usize = 3;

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
    // SAFETY: Window polls run on the AppKit main thread. The lock is released first, so a
    // command handler the system calls from here cannot deadlock on it.
    unsafe { publish(Some(title), if playing { PLAYING } else { PAUSED }) };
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
                // SAFETY: Window polls run on the AppKit main thread, and no lock is held.
                unsafe { publish(None, STOPPED) };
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

/// Queues a remote command. Toggle becomes play or pause by the last reported state, so if
/// Chromium also acts on the same key, both reach the same state instead of undoing each other.
fn queue(command: Option<MediaCommand>) -> isize {
    let Some(playing) = lock(&NOW_PLAYING).as_ref().map(|item| item.playing) else {
        return NOTHING_PLAYING;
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
    HANDLED
}

fn install_commands() {
    static INSTALL: Once = Once::new();
    // SAFETY: Called from window polls, on the AppKit main thread.
    INSTALL.call_once(|| unsafe { add_command_handlers() });
}

/// # Safety
/// Must run on the main thread.
unsafe fn add_command_handlers() {
    let Some(center) = Class::get("MPRemoteCommandCenter") else {
        eprintln!("Sid: MediaPlayer is unavailable, so media keys will not reach pages.");
        return;
    };
    // SAFETY: The command center and its commands live for the process. Each handler block is
    // copied to the heap; the command keeps its own reference to it.
    unsafe {
        let center: id = msg_send![center, sharedCommandCenter];
        let play: id = msg_send![center, playCommand];
        let pause: id = msg_send![center, pauseCommand];
        let toggle: id = msg_send![center, togglePlayPauseCommand];
        for (command, verb) in [
            (play, Some(MediaCommand::Play)),
            (pause, Some(MediaCommand::Pause)),
            (toggle, None),
        ] {
            let _: () = msg_send![command, setEnabled: YES];
            let handler = ConcreteBlock::new(move |_event: id| -> isize { queue(verb) }).copy();
            let _: id = msg_send![command, addTargetWithHandler: &*handler];
        }
    }
}

/// Shows the title and playback state in Now Playing; with no title, clears the item.
///
/// # Safety
/// Must run on the main thread.
unsafe fn publish(title: Option<&str>, state: usize) {
    let Some(center) = Class::get("MPNowPlayingInfoCenter") else {
        return;
    };
    // SAFETY: The strings, number and dictionary are autoreleased; the info center copies the
    // dictionary. The key constants are immutable strings from MediaPlayer.
    unsafe {
        let center: id = msg_send![center, defaultCenter];
        let info: id = match title {
            Some(title) => {
                let title: id = msg_send![NSString::alloc(nil).init_str(title), autorelease];
                let rate: f64 = if state == PLAYING { 1.0 } else { 0.0 };
                let rate: id = msg_send![class!(NSNumber), numberWithDouble: rate];
                let keys = [
                    MPMediaItemPropertyTitle,
                    MPNowPlayingInfoPropertyPlaybackRate,
                ];
                let values = [title, rate];
                msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr() forKeys: keys.as_ptr() count: keys.len()]
            }
            None => nil,
        };
        let _: () = msg_send![center, setNowPlayingInfo: info];
        let _: () = msg_send![center, setPlaybackState: state];
    }
}
