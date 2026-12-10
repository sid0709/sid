//! Recorded routines: the steps a person did on a page (opening a page, clicking, typing,
//! choosing, scrolling, waiting) kept under a name, to be done again later, shown step by step, or
//! turned into a prompt for the agent. Recording and replay are the window's; this is what they
//! keep and the rules that make a routine safe to keep and to share.
//!
//! * Text typed into a secret field (a password, a card, a one-time code, a PIN) is never kept:
//!   the step keeps a placeholder, and replay asks the person to type it. The check is made when a
//!   step is recorded and again whenever a routine is loaded or imported, so a file that says a
//!   password field is an ordinary one is not believed.
//! * Replay pauses at every serious step (a payment, a sign-in, a deletion, a message that goes
//!   out) until the person does it themselves.
//! * A routine imported from a file is checked as a stranger's: web addresses only, bounded sizes.

use serde::{Deserialize, Serialize};

use crate::{
    schedule::{Moment, clip, lenient},
    sensitive::{self, Sensitivity},
};

mod action;
mod limits;
mod model;
mod step;
mod target;
#[cfg(test)]
mod tests;

pub use action::*;
pub use limits::*;
pub use model::*;
pub use target::*;
