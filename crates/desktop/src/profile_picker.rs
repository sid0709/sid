use std::io;

use browser_core::ProfileIdentity;
use gpui::{
    AppContext as _, Context, Div, Entity, Focusable as _, FontWeight, Render, SharedString,
    Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    address_bar::{AddressBar, CancelEdit, Submit},
    app,
    chrome::{self, popup::toolbar::profile_mark},
    icons::{icon, mark},
    lively::Palette,
    toolbar::round_button,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickerMode {
    List,
    Add,
    Rename(u64),
    Remove(u64),
}

pub(crate) struct ProfilePicker {
    mode: PickerMode,
    menu: Option<u64>,
    input: Entity<AddressBar>,
    error: Option<SharedString>,
    light: bool,
}

impl ProfilePicker {
    pub(crate) fn new(
        mode: PickerMode,
        light: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut picker = Self {
            mode: PickerMode::List,
            menu: None,
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Profile name")),
            error: None,
            light,
        };
        picker.show(mode, window, cx);
        picker
    }

    pub(crate) fn show(&mut self, mode: PickerMode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        self.menu = None;
        self.error = None;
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
            PickerMode::Add => match app::update_profiles(cx, |profiles| profiles.add(&name)) {
                Ok(id) => {
                    self.show(PickerMode::List, window, cx);
                    self.open(Some(id), window, cx);
                }
                Err(error) => self.show_error(error, cx),
            },
            PickerMode::Rename(id) => {
                match app::update_profiles(cx, |profiles| profiles.rename(id, &name)) {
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
            PickerMode::List => {}
        }
    }

    fn show_error(&mut self, error: io::Error, cx: &mut Context<Self>) {
        self.error = Some(error.to_string().into());
        cx.notify();
    }
}

impl Render for ProfilePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = chrome::palette(self.light);
        div()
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
                _ => self.form(palette, cx),
            })
    }
}

impl ProfilePicker {
    fn list(&self, window: &Window, palette: Palette, cx: &Context<Self>) -> Div {
        let width = (window.viewport_size().width.to_f64() as f32 - 64.).min(880.);
        let columns = ((width + 16.) / 176.).floor().clamp(2., 4.);
        let card_width = (width - 16. * (columns - 1.)) / columns - 0.5;
        let profiles = app::directory(cx);

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("profile-picker-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .mx_auto()
                            .w(px(width))
                            .pt(px(24.))
                            .pb(px(24.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .text_center()
                                    .gap(px(16.))
                                    .pb(px(20.))
                                    .child(
                                        div()
                                            .size(px(92.))
                                            .rounded(px(20.))
                                            .border_1()
                                            .border_color(rgb(palette.line))
                                            .bg(rgb(if palette.dark { 0x10121c } else { palette.surface }))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(mark(58.)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(32.))
                                            .line_height(px(40.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Who’s using Sid?"),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(570.))
                                            .text_color(rgb(palette.muted))
                                            .child("Choose a profile to open its own window, with separate sign-ins, history, bookmarks, and tabs."),
                                    ),
                            )
                            .when_some(self.error.clone(), |body, error| {
                                body.child(error_message(error, palette).mb(px(12.)))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(16.))
                                    .children(profiles.profiles().iter().map(|profile| {
                                        self.card(profile, card_width, palette, cx)
                                    }))
                                    .child(self.add_card(card_width, palette, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .justify_between()
                    .px(px(24.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(rgb(palette.line))
                    .child(
                        action("guest-mode", "Guest mode", palette, true)
                            .child(icon("guest", 14., chrome::accent(palette)))
                            .on_click(cx.listener(|picker, _, window, cx| picker.open(None, window, cx))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(rgb(palette.muted))
                            .child(icon("import", 15., palette.muted))
                            .child(div().truncate().child("Import from Chrome or Safari…")),
                    )
                    .child(
                        div()
                            .id("show-profiles-on-startup")
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(rgb(palette.outline))
                                    .when(profiles.show_on_startup, |check| {
                                        check.bg(rgb(crate::lively::ACCENT)).child(icon("check", 14., 0xffffff))
                                    }),
                            )
                            .child("Show on startup")
                            .on_click(cx.listener(|picker, _, _, cx| {
                                if let Err(error) = app::update_profiles(cx, |profiles| {
                                    profiles.show_on_startup = !profiles.show_on_startup;
                                    Ok(())
                                }) {
                                    picker.show_error(error, cx);
                                }
                            })),
                    ),
            )
    }

    fn card(
        &self,
        profile: &ProfileIdentity,
        width: f32,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = profile.id;
        div()
            .id(("profile-card", id))
            .relative()
            .when(self.menu == Some(id), |card| {
                card.on_mouse_down_out(cx.listener(move |picker, _, _, cx| {
                    if picker.menu == Some(id) {
                        picker.menu = None;
                        cx.notify();
                    }
                }))
            })
            .child(
                card("open-profile", id, width, palette)
                    .bg(rgb(if palette.dark {
                        0x141419
                    } else {
                        palette.surface
                    }))
                    .on_click(
                        cx.listener(move |picker, _, window, cx| picker.open(Some(id), window, cx)),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(24.))
                            .text_center()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(profile.name.clone()),
                    )
                    .child(profile_mark(76., Some(id)))
                    .child(
                        div()
                            .h(px(18.))
                            .text_size(px(12.))
                            .text_color(rgb(palette.muted))
                            .when(id == 0, |label| label.child("Default profile")),
                    ),
            )
            .child(
                div().absolute().top(px(10.)).right(px(8.)).child(
                    round_button("profile-options", 28., palette, true)
                        .id(("profile-options", id))
                        .occlude()
                        .child(icon("menu", 16., palette.muted))
                        .on_click(cx.listener(move |picker, _, _, cx| {
                            picker.menu = (picker.menu != Some(id)).then_some(id);
                            cx.notify();
                        })),
                ),
            )
            .when(self.menu == Some(id), |card| {
                card.child(
                    div()
                        .id(("profile-card-menu", id))
                        .absolute()
                        .top(px(44.))
                        .left(px(10.))
                        .right(px(10.))
                        .occlude()
                        .rounded(px(12.))
                        .p(px(6.))
                        .border_1()
                        .border_color(rgb(palette.outline))
                        .bg(rgb(palette.surface))
                        .shadow(palette.panel_lift())
                        .child(action("rename-profile", "Rename", palette, false).on_click(
                            cx.listener(move |picker, _, window, cx| {
                                picker.show(PickerMode::Rename(id), window, cx);
                            }),
                        ))
                        .when(id != 0, |menu| {
                            menu.child(
                                action("remove-profile", "Remove from picker…", palette, false)
                                    .on_click(cx.listener(move |picker, _, window, cx| {
                                        picker.show(PickerMode::Remove(id), window, cx);
                                    })),
                            )
                        }),
                )
            })
    }

    fn add_card(&self, width: f32, palette: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let accent = chrome::accent(palette);
        card("add-profile-card", 0, width, palette)
            .on_click(cx.listener(|picker, _, window, cx| picker.show(PickerMode::Add, window, cx)))
            .child(
                div()
                    .size(px(76.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(if palette.dark { 0x12192a } else { 0xe8eeff }))
                    .child(icon("plus", 34., accent)),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Add"))
    }

    fn form(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let (title, button) = match self.mode {
            PickerMode::Add => ("Add a profile", "Create profile"),
            PickerMode::Rename(_) => ("Rename profile", "Save"),
            PickerMode::Remove(_) => ("Remove this profile?", "Remove from picker"),
            PickerMode::List => unreachable!(),
        };
        div()
            .flex_1()
            .flex().items_center().justify_center().p(px(24.))
            .child(
                div().w_full().max_w(px(380.)).flex().flex_col().gap(px(16.))
                    .child(
                        div().text_size(px(26.)).line_height(px(34.))
                            .font_weight(FontWeight::SEMIBOLD).child(title),
                    )
                    .when(matches!(self.mode, PickerMode::Remove(_)), |form| {
                        form.child(div().text_color(rgb(palette.muted)).child(
                            "The profile will disappear from the picker. Its saved data will stay on disk.",
                        ))
                    })
                    .when(matches!(self.mode, PickerMode::Add | PickerMode::Rename(_)), |form| {
                        form.child(
                            div().px(px(12.)).py(px(7.)).rounded(px(10.)).border_1()
                                .border_color(rgb(palette.outline)).bg(rgb(palette.surface))
                                .child(self.input.clone()),
                        )
                    })
                    .when_some(self.error.clone(), |form, error| form.child(error_message(error, palette)))
                    .child(
                        div().flex().justify_end().gap(px(8.))
                            .child(action("cancel-profile", "Cancel", palette, false).on_click(
                                cx.listener(|picker, _, window, cx| picker.show(PickerMode::List, window, cx)),
                            ))
                            .child(action("confirm-profile", button, palette, true).on_click(
                                cx.listener(|picker, _, window, cx| picker.submit(window, cx)),
                            )),
                    ),
            )
    }
}

fn card(label: &'static str, id: u64, width: f32, palette: Palette) -> Stateful<Div> {
    div()
        .id((label, id))
        .w(px(width))
        .h(px(180.))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .rounded(px(18.))
        .border_1()
        .border_color(rgb(palette.outline))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}

fn action(id: &'static str, label: &'static str, palette: Palette, primary: bool) -> Stateful<Div> {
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
        .child(div().truncate().child(label))
}

fn error_message(error: SharedString, palette: Palette) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(palette.amber))
        .child(error)
}
