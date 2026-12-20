//! What macOS says about Sid and a privacy list with switches (the camera, the microphone, speech recognition), and
//! asking macOS the first time, which is what puts Sid in such a list: none of them takes an app dropped on it.
#![allow(unexpected_cfgs)]

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use block::ConcreteBlock;
use cocoa::base::{BOOL, id, nil};
use objc::{class, msg_send, runtime::Class, sel, sel_impl};

use super::{Access, macos::ns_string};
use crate::app::system_pane::SystemPane;

/// How long an answer is kept for the screens that draw it: Settings asks each time it is drawn.
const KEEP: Duration = Duration::from_secs(2);

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeVideo: id;
    static AVMediaTypeAudio: id;
}

thread_local! {
    /// The answers of the last couple of seconds, with when macOS gave them.
    static KEPT: RefCell<Vec<(SystemPane, Instant, Option<Access>)>> = const { RefCell::new(Vec::new()) };
}

/// What macOS says now, asked afresh; none for a list it says nothing about (Full Disk Access).
pub(super) fn now(pane: SystemPane) -> Option<Access> {
    match pane {
        // SAFETY: AVFoundation's own constants, set when the framework loads.
        SystemPane::Camera => media(unsafe { AVMediaTypeVideo }),
        SystemPane::Microphone => media(unsafe { AVMediaTypeAudio }),
        SystemPane::SpeechRecognition => speech(),
        _ => None,
    }
}

/// What macOS said in the last couple of seconds, or now.
pub(super) fn kept(pane: SystemPane) -> Option<Access> {
    KEPT.with_borrow_mut(|kept| {
        if let Some((_, at, access)) = kept.iter().find(|(seen, ..)| *seen == pane)
            && at.elapsed() < KEEP
        {
            return *access;
        }
        let access = now(pane);
        kept.retain(|(seen, ..)| *seen != pane);
        kept.push((pane, Instant::now(), access));
        access
    })
}

/// Drops the kept answers, so the next look asks macOS.
pub(super) fn forget() {
    KEPT.with_borrow_mut(Vec::clear);
}

/// `AVAuthorizationStatus`.
fn media(kind: id) -> Option<Access> {
    // SAFETY: a class message of AVFoundation's on the main thread; it reads the answer and returns a number.
    let status: isize =
        unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: kind] };
    match status {
        0 => Some(Access::Unasked),
        1 => Some(Access::Restricted),
        2 => Some(Access::Denied),
        3 => Some(Access::Allowed),
        _ => None,
    }
}

/// `SFSpeechRecognizerAuthorizationStatus`, which orders denied and restricted the other way round.
fn speech() -> Option<Access> {
    let recognizer = Class::get("SFSpeechRecognizer")?;
    // SAFETY: a class message of the Speech framework's, which reads the answer and returns a number.
    let status: isize = unsafe { msg_send![recognizer, authorizationStatus] };
    match status {
        0 => Some(Access::Unasked),
        1 => Some(Access::Denied),
        2 => Some(Access::Restricted),
        3 => Some(Access::Allowed),
        _ => None,
    }
}

/// Asks macOS for `pane` the first time: macOS shows its own question, and Sid is in the list after it whatever the
/// answer. False when it cannot ask: Sid's Info.plist gives no reason for it (macOS would stop Sid, as in a bare
/// build), or the list is not one of these.
pub(super) fn request(pane: SystemPane) -> bool {
    let (reason, kind) = match pane {
        // SAFETY: as in `now`.
        SystemPane::Camera => ("NSCameraUsageDescription", unsafe { AVMediaTypeVideo }),
        SystemPane::Microphone => ("NSMicrophoneUsageDescription", unsafe { AVMediaTypeAudio }),
        SystemPane::SpeechRecognition => ("NSSpeechRecognitionUsageDescription", nil),
        _ => return false,
    };
    if !has_reason(reason) {
        return false;
    }
    if kind != nil {
        let answered = ConcreteBlock::new(|_allowed: BOOL| {}).copy();
        // SAFETY: the handler parameter is not nullable, so it gets an empty block, which AVFoundation copies.
        unsafe {
            let _: () = msg_send![class!(AVCaptureDevice),
                requestAccessForMediaType: kind completionHandler: &*answered];
        }
        return true;
    }
    let Some(recognizer) = Class::get("SFSpeechRecognizer") else {
        return false;
    };
    let answered = ConcreteBlock::new(|_status: isize| {}).copy();
    // SAFETY: as above; the Speech framework copies the block.
    unsafe {
        let _: () = msg_send![recognizer, requestAuthorization: &*answered];
    }
    true
}

/// Whether Sid's Info.plist says why it asks, which macOS shows in its question.
fn has_reason(key: &str) -> bool {
    // SAFETY: the main bundle's dictionary, read on the main thread; the key is autoreleased into its pool.
    unsafe {
        let bundle: id = msg_send![class!(NSBundle), mainBundle];
        let reason: id = msg_send![bundle, objectForInfoDictionaryKey: ns_string(key)];
        reason != nil
    }
}
