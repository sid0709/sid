//! A pinned extension's button on the toolbar, and what pressing it does.

use gpui::{AnyElement, Context, MouseButton, Window, div, img, prelude::*, px, rgb};
use raw_window_handle::HasWindowHandle;

use crate::{
    chrome::popup::Popup, hint::hint, icons::icon, lively::Palette, toolbar::MENU_BUTTON_SIZE,
    window::BrowserWindow,
};

/// The button of the `index`th extension on the toolbar: its own picture, its name under the
/// pointer. A press opens its popup; the right button opens the menu of extensions.
pub(crate) fn button(
    browser: &BrowserWindow,
    index: usize,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let pinned = browser.extension_bar.pinned();
    let Some(extension) = pinned.get(index) else {
        return div().into_any_element();
    };
    let id = extension.id.clone();
    let open = browser.extension_popup.as_deref() == Some(extension.id.as_str());
    let picture = match extension
        .icon
        .as_deref()
        .and_then(|path| browser.extension_bar.icon(path))
    {
        Some(image) => img(image)
            .size(px(18.))
            .flex_none()
            .rounded(px(3.))
            .into_any_element(),
        None => icon("extension", 17., palette.ink).into_any_element(),
    };
    div()
        .id(("extension-button", index))
        .flex_none()
        .size(px(MENU_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .when(open, |button| button.bg(rgb(palette.wash)))
        .hover(move |style| style.bg(rgb(palette.wash)))
        .active(move |style| style.bg(rgb(palette.line)))
        .tooltip(hint(
            extension.name.clone(),
            browser.viewport.overlay_cell(),
            crate::controls::Tones::of(palette).dark,
        ))
        .child(picture)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Extensions, window, cx)),
        )
        .on_click(cx.listener(move |view, _, window, cx| {
            view.press_extension(id.clone(), window, cx);
        }))
        .into_any_element()
}

impl BrowserWindow {
    /// An extension's button was pressed, on the toolbar or in the menu of extensions: its popup
    /// opens under the pointer, or closes when it is open. An extension with no popup page opens
    /// its details, where Chromium keeps what it can be told to do.
    pub(crate) fn press_extension(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        if self.extension_popup.as_deref() == Some(id.as_str()) {
            self.close_extension_popup(cx);
            return;
        }
        let Some(extension) = self
            .extension_bar
            .all()
            .iter()
            .find(|extension| extension.id == id)
        else {
            return;
        };
        if !extension.enabled || extension.popup.is_none() {
            self.open_extensions(engine_cef::ExtensionsPage::Details(id), window, cx);
            return;
        }
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let pointer = window.mouse_position();
        let anchor = (pointer.x.to_f64() as i32, pointer.y.to_f64() as i32);
        match self.engine.open_extension_popup(&id, parent, anchor) {
            Ok(()) => {
                self.extension_popup = Some(id);
                cx.notify();
            }
            Err(error) => {
                drop(window.prompt(
                    gpui::PromptLevel::Warning,
                    crate::locale::t("Could not open the extension"),
                    Some(&error.to_string()),
                    &[crate::locale::t("OK")],
                    cx,
                ));
            }
        }
    }

    /// Closes the extension popup that is open, if one is.
    pub(crate) fn close_extension_popup(&mut self, cx: &mut Context<Self>) {
        if self.extension_popup.take().is_some() {
            self.engine.close_extension_popup();
            cx.notify();
        }
    }

    /// Notes that the extension popup closed by itself (a click elsewhere, the page closing it).
    pub(crate) fn sync_extension_popup(&mut self, cx: &mut Context<Self>) {
        if self.extension_popup.is_some() && !self.engine.extension_popup_open() {
            self.extension_popup = None;
            cx.notify();
        }
    }
}
