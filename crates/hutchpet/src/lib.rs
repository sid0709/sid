//! Sid's HutchPet: a small sloth in a window of its own that floats over every app and acts out what the agent
//! does, so a person busy with something else sees at a glance when Sid works, waits for them or is done.
//!
//! The clips were made in `sloth-studio`: a C++ motion guide per state, mapped onto the approved Male and Female
//! characters with Higgsfield Muse Video 2.0, then keyed and exported by its `tools/export_app.py` as lossy animated
//! WebP with alpha, 12 fps, 4 s each, on one canvas per character (feet on one line, one scale). A loop's last frame
//! is its first (owner's rule, 12-18), so a loop never looks cut.
//!
//! This crate is the part with no window: which clip plays for what the agent does ([`Director`]), which frame of
//! it shows at a moment ([`frame_at`]) and the clips' frames ([`decode`]). The app draws them.

mod clip;
mod decode;
mod director;

pub use clip::{CLIP_MS, Character, Clip, FPS, FRAMES, frame_at};
pub use decode::{Frames, decode};
pub use director::{Director, Playing, SLEEP_AFTER_MS, STUCK_MS, Want};

#[cfg(test)]
mod tests;
