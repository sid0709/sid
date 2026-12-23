//! Windows media controls are Chromium's own (its `HardwareMediaKeyHandling`, on by default):
//! it takes the media keys and fills the system's media card. Sid adds no item of its own, which
//! would be a second one beside Chromium's.

use super::{MediaCommand, PlaybackState};

pub(super) fn install(_request: fn(Option<MediaCommand>) -> bool) {}

pub(super) fn publish(_title: Option<&str>, _state: PlaybackState) {}
