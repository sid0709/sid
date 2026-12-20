//! A profile's card, as the canvas draws it: 196 by 228, white with a hairline ring, its mark, its
//! name, whether it signed in, and a tag at its foot (open in windows, its proxy, the default one);
//! ⋮ at its corner opens Edit… and Remove from picker…. The card that adds one is a clear one with
//! a rim, a blue disc and "Add profile".

use browser_core::ProfileIdentity;
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, relative};

use super::{
    PickerMode, ProfilePicker,
    look::Look,
    parts::{ON_CARD, colour_index, mark},
};
use crate::{app, chrome::plain, icons::icon};

/// A card's size, and the room inside it.
const WIDTH: f32 = 196.;
const HEIGHT: f32 = 228.;

/// What the tag at a card's foot says, and whether it is the green of an open profile.
fn tag(profile: &ProfileIdentity, windows: usize) -> Option<(String, bool)> {
    if windows > 0 {
        let text = if windows == 1 {
            "Open in 1 window".to_owned()
        } else {
            format!("Open in {windows} windows")
        };
        return Some((text, true));
    }
    if let Some(proxy) = &profile.proxy {
        return Some((format!("Proxy · {}", proxy.kind.title()), false));
    }
    (profile.id == 0).then(|| ("Default profile".to_owned(), false))
}

/// The line under a card's name: whether the profile signed in, after "Default" for the default.
fn meta(profile: &ProfileIdentity) -> &'static str {
    match (profile.id == 0, profile.picture.is_some()) {
        (true, true) => "Default · Signed in",
        (true, false) => "Default · Not signed in",
        (false, true) => "Signed in",
        (false, false) => "Not signed in",
    }
}

impl ProfilePicker {
    pub(super) fn card(
        &self,
        profile: &ProfileIdentity,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = profile.id;
        let open = self.menu == Some(id);
        let (card, card_hover) = (look.card, look.card_hover);
        let (rest, hover) = (look.card_shadow(false), look.card_shadow(true));
        let tag = tag(profile, app::open_window_count(id, cx));
        div()
            .id(("profile-card", id))
            .relative()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .when(open, |card| {
                card.on_mouse_down_out(cx.listener(move |picker, _, _, cx| {
                    if picker.menu == Some(id) {
                        picker.menu = None;
                        cx.notify();
                    }
                }))
            })
            .child(
                div()
                    .id(("open-profile", id))
                    .size_full()
                    .pt(px(24.))
                    .px(px(14.))
                    .pb(px(16.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .rounded(px(18.))
                    .bg(card)
                    .shadow(rest)
                    .cursor_pointer()
                    .hover(move |style| style.bg(card_hover).shadow(hover.clone()))
                    .text_center()
                    .child(mark(
                        look,
                        ON_CARD,
                        Some(id),
                        colour_index(id, cx),
                        &profile.name,
                        cx,
                    ))
                    .child(
                        div()
                            .mt(px(14.))
                            .max_w(relative(1.))
                            .truncate()
                            .text_size(px(16.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(profile.name.clone()),
                    )
                    .child(
                        div()
                            .max_w(relative(1.))
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.tk.ink_secondary)
                            .child(meta(profile)),
                    )
                    .child(div().flex_1())
                    .children(tag.map(|(text, green)| pill(text, green, look)))
                    .on_click(
                        cx.listener(move |picker, _, window, cx| picker.open(Some(id), window, cx)),
                    ),
            )
            .child(self.options_button(id, open, look, cx))
            .when(open, |card| card.child(self.card_menu(id, look, cx)))
    }

    /// ⋮ at the card's top right: 32 across, 10 round, washed while its menu is open.
    fn options_button(
        &self,
        id: u64,
        open: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let wash = gpui::Rgba {
            a: if open { 0.08 } else { 0.06 },
            ..gpui::rgb(if look.dark { 0xF2EDE6 } else { 0x15110C })
        };
        div()
            .id(("profile-options", id))
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .size(px(32.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .cursor_pointer()
            .when(open, |button| button.bg(wash))
            .hover(move |style| style.bg(wash))
            .child(icon("menu-dots", 16., plain(look.tk.ink_icon)))
            .on_click(cx.listener(move |picker, _, _, cx| {
                picker.menu = (picker.menu != Some(id)).then_some(id);
                cx.notify();
            }))
    }

    /// The card's menu, under ⋮: Edit…, and for any profile but the default, Remove from picker….
    fn card_menu(&self, id: u64, look: Look, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(("profile-card-menu", id))
            .absolute()
            .top(px(44.))
            .right(px(8.))
            .w(px(196.))
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .occlude()
            .rounded(px(14.))
            .bg(look.card)
            .shadow(look.pop_shadow())
            .child(
                menu_row(
                    "rename-profile",
                    "pencil",
                    "Edit\u{2026}",
                    look.tk.ink,
                    look,
                )
                .on_click(cx.listener(move |picker, _, window, cx| {
                    picker.show(PickerMode::Rename(id), window, cx);
                })),
            )
            .when(id != 0, |menu| {
                menu.child(div().h(px(1.)).mx(px(6.)).my(px(4.)).bg(look.line))
                    .child(
                        menu_row(
                            "remove-profile",
                            "trash",
                            "Remove from picker…",
                            look.danger,
                            look,
                        )
                        .on_click(cx.listener(
                            move |picker, _, window, cx| {
                                picker.show(PickerMode::Remove(id), window, cx);
                            },
                        )),
                    )
            })
    }

    pub(super) fn add_card(&self, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let (rest, rim, hover, rim_hover) =
            (look.add, look.add_rim, look.add_hover, look.add_rim_hover);
        div()
            .id("add-profile-card")
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .pt(px(24.))
            .px(px(14.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .rounded(px(18.))
            .bg(rest)
            .border(px(1.5))
            .border_color(rim)
            .hover(move |style| style.bg(hover).border_color(rim_hover))
            .cursor_pointer()
            .text_center()
            .child(
                div()
                    .size(px(76.))
                    .flex_none()
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(look.add_disc)
                    .child(icon("plus", 30., plain(look.accent))),
            )
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Add profile"),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.tk.ink_secondary)
                    .child("A window of its own"),
            )
            .on_click(cx.listener(|picker, _, window, cx| picker.show(PickerMode::Add, window, cx)))
    }
}

/// The tag at a card's foot: 22 tall, 7 round; green with a dot for an open profile, grey otherwise.
fn pill(text: String, green: bool, look: Look) -> Div {
    div()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(7.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(if green { look.open_wash } else { look.grey })
        .text_color(if green {
            look.open_ink
        } else {
            look.tk.ink_secondary
        })
        .when(green, |pill| {
            pill.child(div().size(px(6.)).rounded_full().bg(look.open_dot))
        })
        .child(SharedString::from(text))
}

/// A row of a card's menu: 36 tall, its icon (15) and its words, in `ink`.
fn menu_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    ink: gpui::Rgba,
    look: Look,
) -> Stateful<Div> {
    let wash = look.grey;
    div()
        .id(id)
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .cursor_pointer()
        .hover(move |style| style.bg(wash))
        .child(icon(glyph, 15., plain(ink)))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: u64) -> ProfileIdentity {
        ProfileIdentity {
            id,
            name: "Research".into(),
            color: None,
            blocks_ads: None,
            proxy: None,
            ip_protection: None,
            picture: None,
        }
    }

    #[test]
    fn a_card_tags_open_windows_first_then_its_proxy_then_the_default() {
        assert_eq!(
            tag(&profile(3), 2),
            Some(("Open in 2 windows".into(), true))
        );
        assert_eq!(tag(&profile(3), 1), Some(("Open in 1 window".into(), true)));
        assert_eq!(tag(&profile(0), 0), Some(("Default profile".into(), false)));
        assert_eq!(tag(&profile(3), 0), None);
        let mut proxied = profile(3);
        proxied.proxy = Some(browser_core::ProxySettings::default());
        assert!(
            tag(&proxied, 0).is_some_and(|(text, green)| text.starts_with("Proxy · ") && !green)
        );
    }

    #[test]
    fn the_line_under_the_name_says_whether_the_profile_signed_in() {
        assert_eq!(meta(&profile(0)), "Default · Not signed in");
        let mut signed = profile(4);
        signed.picture = Some("AAAA".into());
        assert_eq!(meta(&signed), "Signed in");
    }
}
