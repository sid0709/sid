use browser_core::ProxyKind;
use gpui::{
    Context, Div, Entity, Focusable as _, FontWeight, SharedString, Stateful, Window, div,
    prelude::*, px, rgb, rgba,
};

use crate::{
    address_bar::AddressBar,
    chrome::popup::toolbar::{PROFILE_COLORS, color_mark},
    controls::{self, Tones},
    lively::Palette,
};

use super::{PickerMode, ProfilePicker, error_message};

const COLOR_NAMES: [&str; 6] = ["Blue", "Pink", "Sky", "Purple", "Teal", "Orange"];

#[cfg(target_os = "macos")]
const PROXY_FAILS: &str =
    "If the proxy fails, the profile's pages fail too. The password is kept in the Keychain.";
#[cfg(not(target_os = "macos"))]
const PROXY_FAILS: &str = "If the proxy fails, the profile's pages fail too. The password is kept in the system's credential store.";

impl ProfilePicker {
    /// The sheet, over a ground that keeps the cards from the pointer.
    pub(in crate::profile_picker) fn editor_sheet(
        &self,
        window: &Window,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tones = Tones::of(palette);
        let height = window.viewport_size().height.to_f64() as f32;
        let existing = match self.mode {
            PickerMode::Rename(id) => Some(id),
            _ => None,
        };
        let color = self
            .color
            .map_or_else(|| existing.map_or(0, |id| id as usize), usize::from);
        let footnote = match existing {
            None => {
                "A new profile starts empty: signed out of every site, with no history, bookmarks or memory vault. A vault can be copied in from another profile in Settings."
            }
            Some(0) => "The Default profile is the one the agent works in. It cannot be deleted.",
            Some(_) => "Removing a profile takes it off the picker. Its saved data stays on disk.",
        };
        let content = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(24.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(color_mark(52., color))
                    .child(
                        div()
                            .text_size(px(18.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if existing.is_none() {
                                "New Profile"
                            } else {
                                "Edit Profile"
                            }),
                    ),
            )
            .child(input_field("profile-name", &self.input, window, tones, cx))
            .child(self.colors(color, palette, cx))
            .child(controls::divider(tones))
            .child(toggle_row(
                "Block ads and trackers",
                "In this profile's tabs, with the blocker set up in Settings.",
                controls::switch("profile-blocks", self.editor.blocks_ads, true, tones).on_click(
                    cx.listener(|picker, _, _, cx| {
                        picker.editor.blocks_ads = !picker.editor.blocks_ads;
                        cx.notify();
                    }),
                ),
                tones,
            ))
            .child(controls::divider(tones))
            .child(self.proxy_form(window, palette, cx))
            .child(controls::divider(tones))
            .child(small(footnote, tones.ink_secondary))
            .when_some(self.error.clone(), |content, error| {
                content.child(error_message(error, palette))
            });
        let can_save = self.can_save(cx);
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .p(px(16.))
            .when_some(existing.filter(|id| *id != 0), |footer, id| {
                footer.child(
                    controls::pill(
                        "remove-from-picker",
                        "Remove from picker\u{2026}",
                        false,
                        true,
                        tones,
                    )
                    .on_click(cx.listener(move |picker, _, window, cx| {
                        picker.show(PickerMode::Remove(id), window, cx);
                    })),
                )
            })
            .child(div().flex_1())
            .child(
                controls::pill("cancel-profile", "Cancel", false, true, tones).on_click(
                    cx.listener(|picker, _, window, cx| picker.show(PickerMode::List, window, cx)),
                ),
            )
            .child(
                controls::pill(
                    "confirm-profile",
                    if existing.is_none() { "Create" } else { "Save" },
                    true,
                    can_save,
                    tones,
                )
                .when(can_save, |pill| {
                    pill.on_click(
                        cx.listener(|picker, _, window, cx| picker.save_editor(window, cx)),
                    )
                }),
            );
        let sheet = div()
            .w_full()
            .max_w(px(480.))
            .max_h(px(height - 40.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(tones.hairline))
            .bg(rgb(tones.raised))
            .shadow(palette.panel_lift())
            .child(
                div()
                    .id("profile-editor-scroll")
                    .min_h(px((height - 120.).clamp(0., 360.)))
                    .max_h(px(680.))
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(controls::divider(tones))
            .child(footer);
        div()
            .id("profile-editor")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .px(px(16.))
            .bg(rgba(if tones.dark { 0x0000_0080 } else { 0x0000_0033 }))
            .child(sheet)
    }

    fn colors(&self, selected: usize, palette: Palette, cx: &Context<Self>) -> Div {
        let tones = Tones::of(palette);
        div()
            .flex()
            .gap(px(8.))
            .py(px(2.))
            .children(
                PROFILE_COLORS
                    .into_iter()
                    .enumerate()
                    .map(|(index, color)| {
                        div()
                            .id(("profile-color", index))
                            .relative()
                            .size(px(24.))
                            .rounded_full()
                            .bg(rgb(color))
                            .cursor_pointer()
                            .when(index == selected % PROFILE_COLORS.len(), |swatch| {
                                swatch.child(
                                    div()
                                        .absolute()
                                        .top(px(-3.))
                                        .left(px(-3.))
                                        .size(px(30.))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(rgb(tones.ink)),
                                )
                            })
                            .tooltip(crate::hint::hint(
                                COLOR_NAMES[index],
                                Default::default(),
                                tones.dark,
                            ))
                            .on_click(cx.listener(move |picker, _, _, cx| {
                                picker.color = Some(index as u8);
                                cx.notify();
                            }))
                    }),
            )
    }

    /// The proxy's switch, and with it on, where it is, the login, and a check of what the
    /// sites will see.
    fn proxy_form(&self, window: &Window, palette: Palette, cx: &Context<Self>) -> Div {
        let tones = Tones::of(palette);
        let editor = &self.editor;
        let form = div().flex().flex_col().gap(px(8.)).child(toggle_row(
            "Use a proxy",
            "This profile's pages go out from the proxy's address, never from this Mac's.",
            controls::switch("profile-proxy", editor.uses_proxy, true, tones).on_click(
                cx.listener(|picker, _, _, cx| {
                    picker.editor.uses_proxy = !picker.editor.uses_proxy;
                    cx.notify();
                }),
            ),
            tones,
        ));
        if !editor.uses_proxy {
            return form;
        }
        let kinds = controls::segments(tones).children(ProxyKind::ALL.into_iter().enumerate().map(
            |(index, kind)| {
                controls::segment(
                    ("proxy-kind", index),
                    kind.title(),
                    kind == editor.kind,
                    palette,
                )
                .on_click(cx.listener(move |picker, _, _, cx| {
                    picker.editor.kind = kind;
                    cx.notify();
                }))
            },
        ));
        let complete = self.typed_proxy(cx).is_complete();
        let ready = complete && !editor.checking;
        let check = controls::pill(
            "check-proxy",
            if editor.checking {
                "Checking\u{2026}"
            } else {
                "Check"
            },
            false,
            ready,
            tones,
        )
        .when(ready, |pill| {
            pill.on_click(cx.listener(|picker, _, _, cx| picker.check_typed_proxy(cx)))
        });
        let answer = editor.answer.as_ref().map(|answer| {
            let (text, color, lines) = match answer {
                Ok(exit) => (
                    format!(
                        "{} {}, {}, {}, {} ms",
                        exit.flag(),
                        exit.seen.ip,
                        exit.place(),
                        exit.seen.timezone,
                        exit.seen.ms
                    ),
                    tones.ink,
                    2,
                ),
                Err(problem) => (problem.clone(), tones.amber, 3),
            };
            div()
                .flex_1()
                .min_w_0()
                // On the pill's line.
                .pt(px(9.))
                .text_size(px(12.))
                .line_height(px(15.))
                .text_color(rgb(color))
                .line_clamp(lines)
                .child(text)
        });
        form.child(div().flex().child(kinds))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(input_field("proxy-host", &editor.host, window, tones, cx).flex_1())
                    .child(
                        input_field("proxy-port", &editor.port, window, tones, cx)
                            .flex_none()
                            .w(px(70.)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(input_field("proxy-user", &editor.user, window, tones, cx).flex_1())
                    .child(
                        input_field("proxy-password", &editor.password, window, tones, cx).flex_1(),
                    ),
            )
            .child(input_field("proxy-paste", &editor.paste, window, tones, cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(check)
                    .children(answer),
            )
            .child(small(PROXY_FAILS, tones.ink_tertiary))
    }
}

/// A field of the sheet around an input; a press anywhere in it types there.
fn input_field(
    id: &'static str,
    input: &Entity<AddressBar>,
    window: &Window,
    tones: Tones,
    cx: &gpui::App,
) -> Stateful<Div> {
    let focus = input.read(cx).focus_handle(cx);
    controls::field(focus.is_focused(window), tones)
        .id(id)
        .child(input.clone())
        .on_click(move |_, window, _| window.focus(&focus))
}

/// A switch after its words.
fn toggle_row(
    title: &'static str,
    detail: &'static str,
    switch: Stateful<Div>,
    tones: Tones,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(small(detail, tones.ink_secondary)),
        )
        .child(switch)
}

fn small(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(rgb(color))
        .child(text.into())
}
