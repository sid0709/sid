mod cards;
mod form;
mod import;
mod list;

use std::io;

use gpui::{
    AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _, Render, SharedString,
    Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    address_bar::{AddressBar, CancelEdit, Submit},
    app, chrome,
    lively::Palette,
};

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
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Profile name")),
            error: None,
            theme,
            focus: cx.focus_handle(),
            color: None,
            imports: Default::default(),
        };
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
        self.color = match mode {
            PickerMode::Rename(id) => app::directory(cx)
                .get(id)
                .and_then(|profile| profile.color)
                .or(Some(
                    (id % crate::chrome::popup::toolbar::PROFILE_COLORS.len() as u64) as u8,
                )),
            _ => None,
        };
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
        let name = self.input.read(cx).text().to_owned();
        match self.mode {
            PickerMode::Add => match app::update_profiles(cx, |profiles| {
                let id = profiles.add(&name)?;
                profiles.set_color(id, self.color)?;
                Ok(id)
            }) {
                Ok(id) => {
                    self.show(PickerMode::List, window, cx);
                    self.open(Some(id), window, cx);
                }
                Err(error) => self.show_error(error, cx),
            },
            PickerMode::Rename(id) => {
                match app::update_profiles(cx, |profiles| {
                    profiles.rename(id, &name)?;
                    profiles.set_color(id, self.color)
                }) {
                    Ok(()) => self.show(PickerMode::List, window, cx),
                    Err(error) => self.show_error(error, cx),
                }
            }
            PickerMode::Remove(id) => {
                if app::profile_is_open(id, cx) {
                    self.show_error(io::Error::other("Close this profile’s window first"), cx);
                } else {
                    match app::update_profiles(cx, |profiles| {
                        profiles.remove(id);
                        Ok(())
                    }) {
                        Ok(()) => self.show(PickerMode::List, window, cx),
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
        let palette = chrome::palette(
            self.theme
                .is_light(crate::appearance::system_is_light(window)),
        );
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(if palette.dark {
                0x08080b
            } else {
                palette.canvas
            }))
            .text_color(rgb(palette.ink))
            .font_family(".SystemUIFont")
            .text_size(px(14.))
            .line_height(px(18.))
            .on_action(cx.listener(|_, _: &crate::keymap::CloseTab, window, _| {
                window.remove_window();
            }))
            .on_action(cx.listener(|picker, _: &Submit, window, cx| picker.submit(window, cx)))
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
                PickerMode::List => self.list(window, palette, cx),
                PickerMode::Import(id) => self.import_view(id, palette, cx),
                _ => self.form(palette, cx),
            })
    }
}

fn action(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
    primary: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .px(px(12.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded_full()
        .when(primary, |button| {
            button
                .border_1()
                .border_color(rgb(chrome::accent(palette)))
                .text_color(rgb(chrome::accent(palette)))
        })
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(div().truncate().child(label.into()))
}

fn error_message(error: SharedString, palette: Palette) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(palette.amber))
        .child(error)
}
