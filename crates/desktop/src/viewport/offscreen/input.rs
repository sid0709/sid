use browser_core::TabId;
use engine_cef::{InputModifiers, PointerButton, PointerState};
use gpui::{Context, Div, InteractiveElement, Modifiers, MouseButton, Pixels, Point, px};

use super::ViewportState;
use crate::window::BrowserWindow;

impl ViewportState {
    pub(in crate::viewport) fn bind_input(
        &self,
        mut view: Div,
        pane: Option<TabId>,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
            view = view
                .on_mouse_down(
                    button,
                    cx.listener(move |browser, event: &gpui::MouseDownEvent, window, cx| {
                        if let (Some(id), Some(state), Some(button)) = (
                            pane.or_else(|| browser.tabs.active().map(|tab| tab.id)),
                            browser.viewport.pointer(
                                pane,
                                event.position,
                                event.modifiers,
                                Some(event.button),
                            ),
                            convert_button(event.button),
                        ) {
                            if browser.tabs.active().is_some_and(|tab| tab.id != id) {
                                browser.tabs.activate(id);
                                browser.selection_changed(window, cx);
                            }
                            window.focus(&browser.page_focus);
                            browser.engine.focus_visible_page(id);
                            browser.engine.pointer_click(
                                id,
                                state,
                                button,
                                false,
                                event.click_count,
                            );
                        }
                    }),
                )
                .on_mouse_up(
                    button,
                    cx.listener(move |browser, event: &gpui::MouseUpEvent, _, _| {
                        if let (Some(id), Some(state), Some(button)) = (
                            pane.or_else(|| browser.tabs.active().map(|tab| tab.id)),
                            browser
                                .viewport
                                .pointer(pane, event.position, event.modifiers, None),
                            convert_button(event.button),
                        ) {
                            browser.engine.pointer_click(
                                id,
                                state,
                                button,
                                true,
                                event.click_count,
                            );
                        }
                    }),
                );
        }
        view.on_mouse_move(
            cx.listener(move |browser, event: &gpui::MouseMoveEvent, _, _| {
                if let Some(id) = pane.or_else(|| browser.tabs.active().map(|tab| tab.id))
                    && let Some(state) = browser.viewport.pointer(
                        pane,
                        event.position,
                        event.modifiers,
                        event.pressed_button,
                    )
                {
                    browser.engine.pointer_move(id, state, false);
                }
            }),
        )
        .on_scroll_wheel(
            cx.listener(move |browser, event: &gpui::ScrollWheelEvent, _, _| {
                if let Some(id) = pane.or_else(|| browser.tabs.active().map(|tab| tab.id))
                    && let Some(state) =
                        browser
                            .viewport
                            .pointer(pane, event.position, event.modifiers, None)
                {
                    let delta = event.delta.pixel_delta(px(40.));
                    browser.engine.pointer_scroll(
                        id,
                        state,
                        delta.x.to_f64() as i32,
                        delta.y.to_f64() as i32,
                    );
                }
            }),
        )
        .on_key_down(
            cx.listener(move |browser, event: &gpui::KeyDownEvent, _, cx| {
                let key = &event.keystroke;
                browser.engine.key(
                    &key.key,
                    key.key_char.as_deref(),
                    modifiers(key.modifiers),
                    false,
                );
                cx.stop_propagation();
            }),
        )
        .on_key_up(cx.listener(move |browser, event: &gpui::KeyUpEvent, _, _| {
            let key = &event.keystroke;
            browser
                .engine
                .key(&key.key, None, modifiers(key.modifiers), true);
        }))
    }

    fn pointer(
        &self,
        pane: Option<TabId>,
        position: Point<Pixels>,
        keys: Modifiers,
        pressed: Option<MouseButton>,
    ) -> Option<PointerState> {
        let bounds = if let Some(id) = pane {
            self.bounds_for(id)
        } else {
            self.bounds()
        }?;
        Some(PointerState {
            x: position.x.to_f64() as i32 - bounds.x,
            y: position.y.to_f64() as i32 - bounds.y,
            modifiers: modifiers(keys),
            pressed: pressed.and_then(convert_button),
        })
    }
}

fn convert_button(button: MouseButton) -> Option<PointerButton> {
    match button {
        MouseButton::Left => Some(PointerButton::Left),
        MouseButton::Middle => Some(PointerButton::Middle),
        MouseButton::Right => Some(PointerButton::Right),
        _ => None,
    }
}

fn modifiers(keys: Modifiers) -> InputModifiers {
    InputModifiers {
        shift: keys.shift,
        control: keys.control,
        alt: keys.alt,
        command: keys.platform,
    }
}
