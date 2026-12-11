//! The limits of a routine and the version of its file.

/// The most steps a routine keeps.
pub const MAX_STEPS: usize = 300;
/// The most routines a profile keeps.
pub const MAX_ROUTINES: usize = 40;
/// The most characters of text a step types.
pub(super) const TEXT_CHARS: usize = 2_000;
/// The most characters of any other field.
pub(super) const FIELD_CHARS: usize = 300;
/// The version of the file a routine is exported as.
pub const FORMAT: u32 = 1;
