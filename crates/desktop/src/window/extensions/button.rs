//! A pinned extension's button on the toolbar, and what pressing it does.

use engine_cef::RunOutcome;
use gpui::{
    AnyElement, BoxShadow, Context, FontWeight, MouseButton, Window, div, img, point, prelude::*,
    px, rgb, rgba,
};
use raw_window_handle::HasWindowHandle;

use super::actions::{badge_colors, badge_text};
use crate::{
    chrome::popup::Popup, hint::hint, icons::icon, lively::Palette, toolbar::MENU_BUTTON_SIZE,
    window::BrowserWindow,
};

/// The button of the `index`th extension on the toolbar: its own picture, its name under the
/// pointer. A press opens its popup; the right button opens the menu of extensions. Where Sid's
/// own engine reports the button (`Engine::has_extension_actions`) the picture the extension set
/// for this page, the hint it set and its badge are drawn, and a button the extension turned off
/// for this page is greyed out.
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
    let action = browser.extension_bar.action(&extension.id);
    let picture = match browser
        .extension_bar
        .action_picture(&extension.id)
        .or_else(|| {
            extension
                .icon
                .as_deref()
                .and_then(|path| browser.extension_bar.icon(path))
        }) {
        // The canvas puts an extension on a tile 20 across and 6 round.
        Some(image) => img(image)
            .size(px(20.))
            .flex_none()
            .rounded(px(6.))
            .into_any_element(),
        None => icon("menu-puzzle", 17., palette.icon).into_any_element(),
    };
    // The hint the extension set for this page, else its name.
    let title = action
        .map(|action| action.title.trim())
        .filter(|title| !title.is_empty())
        .map_or_else(|| extension.name.clone(), str::to_owned);
    // False when the extension turned the button off for this page.
    let usable = action.is_none_or(|action| action.visible);
    let badge = action
        .map(|action| badge_text(&action.badge))
        .filter(|text| !text.is_empty())
        .zip(action)
        .map(|(text, action)| {
            let (background, foreground) =
                badge_colors(action.badge_background, action.badge_text_color);
            (text, background, foreground)
        });
    div()
        .id(("extension-button", index))
        .relative()
        .flex_none()
        .size(px(MENU_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .cursor_pointer()
        .when(!usable, |button| button.opacity(0.4))
        .when(open, |button| {
            button.bg(design_tokens::Fills::of(palette.dark).ghost)
        })
        .hover(move |style| style.bg(design_tokens::Fills::of(palette.dark).ghost))
        .active(move |style| style.bg(design_tokens::Fills::of(palette.dark).actions_hover))
        .tooltip(hint(
            title,
            browser.viewport.overlay_cell(),
            crate::controls::Tones::of(palette).dark,
        ))
        .child(picture)
        .when_some(badge, |button, (text, background, foreground)| {
            button.child(
                // As the canvas draws a badge: 14 high and at least as wide, on a ring of the
                // toolbar's own colour that cuts it out of the button.
                div()
                    .absolute()
                    .right(px(1.))
                    .bottom(px(2.))
                    .min_w(px(14.))
                    .h(px(14.))
                    .px(px(3.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .bg(rgba(background))
                    .text_color(rgba(foreground))
                    .text_size(px(9.))
                    .line_height(px(9.))
                    .font_weight(FontWeight::BOLD)
                    .shadow(vec![BoxShadow {
                        color: rgb(palette.canvas).into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(1.5),
                    }])
                    .child(text),
            )
        })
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
        // The extension finds every tab of the window, as in Chrome: tabs not opened yet get
        // their pages first, and the press runs once they are there (`all_tabs.rs`).
        if self.tabs_ready_for_extension(&id, window) {
            self.press_extension_now(id, window, cx);
        }
    }

    /// The press itself, once the window's tabs are there for the extension.
    pub(in crate::window) fn press_extension_now(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(extension) = self
            .extension_bar
            .all()
            .iter()
            .find(|extension| extension.id == id)
        else {
            return;
        };
        let (enabled, has_popup) = (extension.enabled, extension.popup.is_some());
        // Its side panel. Chrome opens it before the popup when the extension asked for that
        // (`openPanelOnActionClick`, `ExtensionActionRunner::RunAction`).
        let has_panel = extension.side_panel.is_some();
        let panel_first = has_panel && extension.panel_on_click;
        // Whether Sid's own engine ran the press and said what to show.
        let mut answered = false;
        // Where Sid's own engine runs the button as Chrome does, it is pressed that way: the
        // extension gets `activeTab` on the page, and one with no popup gets `onClicked`. One with
        // a popup says so, and the popup is opened below as it always was.
        let mut popup = enabled && has_popup;
        if enabled
            && self.engine.has_extension_actions()
            && let Some(tab) = self.tabs.active().map(|tab| tab.id)
        {
            if self
                .extension_bar
                .action(&id)
                .is_some_and(|action| !action.visible)
            {
                // The extension turned its button off for this page: a press does nothing.
                return;
            }
            match self.engine.run_extension_action(tab, &id) {
                RunOutcome::ToggleSidePanel => {
                    self.toggle_extension_panel(&id, window, cx);
                    return;
                }
                RunOutcome::Done => {
                    // `onClicked` went to an extension that shows nothing but its side panel: it
                    // asks for the panel there (`chrome.sidePanel.open`), which only a window of
                    // Chrome's own can give, so Sid opens it as the extension meant.
                    if has_panel && !has_popup {
                        self.toggle_extension_panel(&id, window, cx);
                        return;
                    }
                    // Nothing for Sid to show; the extension may have changed its badge.
                    cx.notify();
                    return;
                }
                RunOutcome::ShowPopup => {
                    popup = has_popup;
                    answered = true;
                }
                RunOutcome::Failed => {}
            }
        }
        if enabled && !answered && has_panel && (panel_first || !has_popup) {
            // The press was not run by Chromium (stock CEF, or no page under it): the side panel
            // opens where Chrome would open it, and where it is all the extension shows.
            self.toggle_extension_panel(&id, window, cx);
            return;
        }
        if !popup {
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

    /// Opens the side panel of the extension `id` at the right of the page, or closes it when it
    /// is the one open (`viewport/extension_panel.rs`).
    pub(crate) fn toggle_extension_panel(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        // The page the extension set for this tab (`chrome.sidePanel.setOptions`), where Sid's
        // own engine says; else the manifest's.
        let path = self
            .tabs
            .active()
            .and_then(|tab| self.engine.extension_panel_path(tab.id, id));
        let shown = if self.engine.extension_panel_id().as_deref() == Some(id) {
            self.engine.toggle_extension_panel(id, parent)
        } else {
            self.engine
                .show_extension_panel(id, path.as_deref(), parent)
        };
        if let Err(error) = shown {
            drop(window.prompt(
                gpui::PromptLevel::Warning,
                crate::locale::t("Could not open the side panel"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
        cx.notify();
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
