mod cards;
mod editor;
mod form;
pub(crate) mod import;
mod list;
mod look;
mod parts;

use std::io;

use gpui::{
    AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _, Render, SharedString,
    Window, div, prelude::*, px,
};

use crate::{
    address_bar::{AddressBar, CancelEdit, Submit},
    app,
};

use look::Look;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerMode {
    List,
    Add,
    Rename(u64),
    Remove(u64),
    Import(u64),
}

pub(crate) struct ProfilePicker {
    mode: PickerMode,
    menu: Option<u64>,
    input: Entity<AddressBar>,
    error: Option<SharedString>,
    theme: browser_core::Theme,
    focus: FocusHandle,
    color: Option<u8>,
    editor: editor::Editor,
    imports: import::Imports,
}

impl ProfilePicker {
    pub(crate) fn new(
        mode: PickerMode,
        theme: browser_core::Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut picker = Self {
            mode: PickerMode::List,
            menu: None,
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Work, Travel, Research…")),
            error: None,
            theme,
            focus: cx.focus_handle(),
            color: None,
            editor: editor::Editor::new(window, cx),
            imports: Default::default(),
        };
        cx.observe(&picker.input, |_, _, cx| cx.notify()).detach();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        picker.show(mode, window, cx);
        picker
    }

    pub(crate) fn set_theme(&mut self, theme: browser_core::Theme) {
        self.theme = theme;
    }

    pub(crate) fn show(&mut self, mode: PickerMode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        self.menu = None;
        self.error = None;
        self.imports.reset();
        let colors = crate::chrome::popup::toolbar::PROFILE_COLORS.len();
        self.color = match mode {
            PickerMode::Rename(id) => app::directory(cx)
                .get(id)
                .and_then(|profile| profile.color)
                .or(Some((id % colors as u64) as u8)),
            // A new profile starts with the next color in turn.
            PickerMode::Add => Some((app::directory(cx).profiles().len() % colors) as u8),
            _ => None,
        };
        match mode {
            PickerMode::Add => self.fill_editor(None, cx),
            PickerMode::Rename(id) => self.fill_editor(Some(id), cx),
            _ => {}
        }
        if matches!(mode, PickerMode::Import(_)) {
            self.discover_import_sources(window, cx);
        }
        let initial = match mode {
            PickerMode::Rename(id) => app::directory(cx)
                .get(id)
                .map(|profile| profile.name.clone()),
            PickerMode::Add => Some(String::new()),
            _ => None,
        };
        if let Some(initial) = initial {
            self.input.update(cx, |input, cx| {
                input.set_text(initial, cx);
                window.focus(&input.focus_handle(cx));
                input.select_entire_address(window, cx);
            });
        } else {
            window.focus(&self.focus);
        }
        cx.notify();
    }

    fn open(&mut self, id: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        match app::open_browser(id, Vec::new(), cx) {
            Ok(()) => window.remove_window(),
            Err(error) => self.show_error(error, cx),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            PickerMode::Add | PickerMode::Rename(_) => self.submit_editor(window, cx),
            PickerMode::Remove(id) => {
                if app::profile_is_open(id, cx) {
                    self.show_error(io::Error::other("Close this profile’s window first"), cx);
                } else {
                    match app::update_profiles(cx, |profiles| {
                        profiles.remove(id);
                        Ok(())
                    }) {
                        Ok(()) => {
                            app::proxy::forget(id, cx);
                            self.show(PickerMode::List, window, cx);
                        }
                        Err(error) => self.show_error(error, cx),
                    }
                }
            }
            PickerMode::List | PickerMode::Import(_) => {}
        }
    }

    fn show_error(&mut self, error: io::Error, cx: &mut Context<Self>) {
        self.error = Some(error.to_string().into());
        cx.notify();
    }
}

impl Render for ProfilePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(
            !self
                .theme
                .is_light(crate::appearance::system_is_light(window)),
        );
        let importing = matches!(self.mode, PickerMode::Import(_));
        div()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.ground)
            .text_color(look.tk.ink)
            .font_family(design_tokens::text::FAMILY)
            .text_size(px(14.))
            .line_height(px(20.))
            .on_action(cx.listener(|_, _: &crate::keymap::CloseTab, window, _| {
                window.remove_window();
            }))
            .on_action(cx.listener(|_, _: &crate::keymap::CloseWindow, window, _| {
                window.remove_window();
            }))
            .on_action(cx.listener(|picker, _: &crate::keymap::Incognito, _, cx| {
                if let Err(error) = app::new_browser_window(app::WindowProfile::Incognito(0), cx) {
                    picker.show_error(error, cx);
                }
            }))
            .on_action(cx.listener(|picker, _: &Submit, window, cx| picker.submit(window, cx)))
            .on_action(cx.listener(
                |picker, _: &crate::address_bar::SiteSearchShortcut, window, cx| {
                    if matches!(picker.mode, PickerMode::Add | PickerMode::Rename(_)) {
                        picker.next_field(window, cx);
                    }
                },
            ))
            .on_action(cx.listener(|picker, _: &CancelEdit, window, cx| {
                picker.show(PickerMode::List, window, cx);
            }))
            .on_action(
                cx.listener(|picker, _: &crate::keymap::Dismiss, window, cx| {
                    if picker.mode != PickerMode::List || picker.menu.is_some() {
                        picker.show(PickerMode::List, window, cx);
                    } else {
                        window.remove_window();
                    }
                }),
            )
            .child(match self.mode {
                PickerMode::Import(id) => self.import_view(id, look, cx).into_any_element(),
                _ => self.list(look, cx).into_any_element(),
            })
            .child(self.footer(look, importing, cx))
            .when(
                matches!(self.mode, PickerMode::Add | PickerMode::Rename(_)),
                |picker| picker.child(self.editor_sheet(window, look, cx)),
            )
            .when_some(
                match self.mode {
                    PickerMode::Remove(id) => Some(id),
                    _ => None,
                },
                |picker, id| picker.child(self.remove_dialog(id, look, cx)),
            )
    }
}

/// What went wrong, in the red of a problem.
fn error_message(error: SharedString, look: Look) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(look.danger)
        .child(error)
}
