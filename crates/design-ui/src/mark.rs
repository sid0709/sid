//! The agent's mark: Sid's logo (`assets/sid-logo.svg`) in Sid's own blue, wherever the agent is
//! shown (owner 12-19: the product's logo in place of the gradient disc the canvas drew).

use design_tokens::SID_BLUE;
use gpui::{Pixels, prelude::*, svg};

/// The agent's mark, `size` across.
pub fn agent_mark(size: Pixels) -> impl IntoElement {
    svg()
        .path("ui/sid-logo")
        .flex_none()
        .size(size)
        .text_color(SID_BLUE)
}
