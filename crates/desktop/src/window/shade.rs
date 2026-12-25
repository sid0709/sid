//! The shadows that fall on the page. The page is a window of the system's own, above all that this
//! one draws: the shadows of a menu, a dialog or a card over it were under it, and a white card on a
//! white page had no edge to tell it by. They are drawn once more over the page here
//! (`platform_windows::shade`), as this window draws them beside it. The popup of an extension is a
//! page itself, and has the line and the shadows of the toolbar's panels from here.

use std::time::Duration;

use design_tokens::{Tokens, popup as measure};
use gpui::Window;
use platform_windows::{
    region::Rounded,
    shade::{Card, Drawn},
};

use super::BrowserWindow;
use crate::{
    app::hwnd,
    chrome::{
        motion,
        popup::{Popup, look},
    },
    viewport::{Cut, in_pixels},
};

impl BrowserWindow {
    /// Has what stands over the pages now cast its shadows on them. Each tick does it once the pages
    /// are placed (`place_pages.rs`), as the shadows fall on what is seen of them.
    pub(super) fn cast_shades(&mut self, window: &Window) {
        let mut cards: Vec<Card> = self
            .viewport
            .cuts()
            .into_iter()
            .flatten()
            .filter_map(card)
            .collect();
        if let Some(place) = self.engine.extension_popup_form() {
            let edge = look::edge(Popup::Extensions, Tokens::of(!self.is_light()));
            let scale = window.scale_factor();
            cards.push(Card {
                place,
                shadows: edge.iter().map(|layer| in_pixels(layer, scale)).collect(),
                drawn: Drawn::AsWindow,
            });
        }
        let arrival = if motion::reduced() {
            Duration::ZERO
        } else {
            Duration::from_millis(measure::ENTER_MS)
        };
        let cast = hwnd::of(window)
            .map_err(|error| error.to_string())
            .and_then(|handle| {
                self.shade
                    .cast(handle, &cards, arrival)
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = cast {
            engine_cef::diagnostic("window", &format!("the shadows over the page: {error}"));
        }
    }
}

/// The card that is drawn at `cut`, if it casts a shadow.
fn card(cut: Cut) -> Option<Card> {
    let shadows: Vec<_> = cut.shadows.into_iter().flatten().collect();
    (!shadows.is_empty()).then_some(Card {
        place: Rounded {
            edges: cut.place.pixels,
            radius: cut.place.radius as f32 * cut.scale,
        },
        shadows,
        drawn: Drawn::ByApp,
    })
}
