//! The task manager is drawn as a dialog of its own (`window/task_manager.rs`), as the command bar
//! is, and not as one of the panels that the popups' one frame draws: this is what that frame
//! draws for it, which is nothing.

use gpui::{Context, Div, div};

use crate::{lively::Palette, window::BrowserWindow};

pub(super) fn panel(_: Palette, _: &Context<BrowserWindow>) -> Div {
    div()
}
