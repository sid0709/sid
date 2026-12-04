//! Windows media controls. Not built yet: the Now Playing item and the media keys stay inert.

use super::{MediaCommand, PlaybackState};

pub(super) fn install(_request: fn(Option<MediaCommand>) -> bool) {}

pub(super) fn publish(_title: Option<&str>, _state: PlaybackState) {}
