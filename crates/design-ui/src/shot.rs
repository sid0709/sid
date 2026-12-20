//! A picture shown in a row: a screen the agent looked at, kept small.

use std::sync::Arc;

use design_tokens::shot;
use gpui::{App, RenderImage, Window, img, prelude::*};

/// A picture at its own size, no wider than the row it is in, with the corners of a card.
#[derive(IntoElement)]
pub struct Shot {
    image: Arc<RenderImage>,
}

impl Shot {
    pub fn new(image: Arc<RenderImage>) -> Self {
        Self { image }
    }
}

impl RenderOnce for Shot {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        img(self.image).max_w_full().rounded(shot::RADIUS)
    }
}
