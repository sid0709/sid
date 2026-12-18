//! A switch, as the canvas draws one (`.sw`): a pill track, grey off and ink on, with a white knob.
//! Turned, the knob slides for `switch::SLIDE` on the canvas's curve while the track's colour
//! fades for `switch::FADE` on CSS's `ease`.

use std::time::Instant;

use design_tokens::{radius, shadow, switch};
use gpui::{App, ClickEvent, ElementId, Window, div, prelude::*};

use crate::{
    Press, Ui,
    motion::{FADE, SLIDE, Transition, mix},
};

#[derive(IntoElement)]
pub struct Switch {
    ui: Ui,
    id: ElementId,
    on: bool,
    small: bool,
    press: Option<Press>,
}

impl Switch {
    pub fn new(ui: Ui, id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            ui,
            id: id.into(),
            on,
            small: false,
            press: None,
        }
    }

    /// The small switch, as in a list of extensions.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

/// Where the knob and the track's colour are on their way.
struct Turning {
    knob: Transition,
    track: Transition,
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let on = self.on;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Turning {
            knob: Transition::at(on),
            track: Transition::at(on),
        });
        let now = Instant::now();
        let (knob, track, moving) = state.update(cx, |turning, _| {
            turning.knob.turn(on, now, SLIDE);
            turning.track.turn(on, now, FADE);
            let (knob, sliding) = turning.knob.sample(now, SLIDE);
            let (track, fading) = turning.track.sample(now, FADE);
            (knob, track, sliding || fading)
        });
        if moving {
            window.request_animation_frame();
        }
        let (width, height, size, travel) = if self.small {
            (
                switch::SMALL_WIDTH,
                switch::SMALL_HEIGHT,
                switch::SMALL_KNOB,
                switch::SMALL_TRAVEL,
            )
        } else {
            (switch::WIDTH, switch::HEIGHT, switch::KNOB, switch::TRAVEL)
        };
        let knob = div()
            .absolute()
            .top(switch::INSET)
            .left(switch::INSET + travel * knob)
            .size(size)
            .rounded(radius::PILL)
            .bg(tk.switch_knob)
            .shadow(shadow(tk.shadow_knob));
        #[cfg(test)]
        let knob = knob.debug_selector(|| "switch-knob".into());
        div()
            .id(self.id)
            .flex_none()
            .relative()
            .w(width)
            .h(height)
            .rounded(radius::PILL)
            .bg(mix(tk.switch_off, tk.switch_on, track))
            .cursor_pointer()
            .when_some(self.press, |track, press| track.on_click(press))
            .child(knob)
    }
}
