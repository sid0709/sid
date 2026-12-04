//! Media controls for platforms Sid does not ship on. Nothing is shown and no keys are received.

use super::{MediaCommand, PlaybackState};

pub(super) fn install(_request: fn(Option<MediaCommand>) -> bool) {}

pub(super) fn publish(_title: Option<&str>, _state: PlaybackState) {}
