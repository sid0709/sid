//! The macOS Now Playing item and the remote command center, which receives the media keys.

use block::ConcreteBlock;
use cocoa::{
    base::{YES, id, nil},
    foundation::NSString,
};
use objc::{class, msg_send, runtime::Class, sel, sel_impl};

use super::{MediaCommand, PlaybackState};

#[link(name = "MediaPlayer", kind = "framework")]
unsafe extern "C" {
    static MPMediaItemPropertyTitle: id;
    static MPNowPlayingInfoPropertyPlaybackRate: id;
}

/// MPRemoteCommandHandlerStatus values.
const HANDLED: isize = 0;
const NOTHING_PLAYING: isize = 120;
/// MPNowPlayingPlaybackState values.
const PLAYING: usize = 1;
const PAUSED: usize = 2;
const STOPPED: usize = 3;

/// Registers the media key handlers once. Called from a window poll on the main thread.
pub(super) fn install(request: fn(Option<MediaCommand>) -> bool) {
    // SAFETY: Called from window polls, on the AppKit main thread.
    unsafe { add_command_handlers(request) };
}

/// Shows the title and playback state in Now Playing; with no title, clears the item.
pub(super) fn publish(title: Option<&str>, state: PlaybackState) {
    let state = match state {
        PlaybackState::Playing => PLAYING,
        PlaybackState::Paused => PAUSED,
        PlaybackState::Stopped => STOPPED,
    };
    // SAFETY: Window polls run on the AppKit main thread.
    unsafe { publish_info(title, state) };
}

/// # Safety
/// Must run on the main thread.
unsafe fn add_command_handlers(request: fn(Option<MediaCommand>) -> bool) {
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
            let handler = ConcreteBlock::new(move |_event: id| -> isize {
                if request(verb) {
                    HANDLED
                } else {
                    NOTHING_PLAYING
                }
            })
            .copy();
            let _: id = msg_send![command, addTargetWithHandler: &*handler];
        }
    }
}

/// # Safety
/// Must run on the main thread.
unsafe fn publish_info(title: Option<&str>, state: usize) {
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
