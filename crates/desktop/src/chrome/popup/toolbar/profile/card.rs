//! The card at the top of the profile menu, as the canvas draws it: the mark of the profile, large
//! and ringed, its name, the account it is signed in as, whether its sync is on, and the way to
//! manage the account. A profile with no account says what it is instead.

use design_tokens::{Tokens, radius};
use gpui::{
    Background, BoxShadow, Context, Div, FontWeight, Stateful, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgb, rgba, solid_background,
};

use super::super::{
    avatar::{colour_of, profile_avatar},
    listen,
};
use crate::{
    chrome::accent,
    icons::icon,
    lively::{self, Palette},
    window::BrowserWindow,
};

/// The pale end of the card's ground, where it fades into the cream of the canvas.
const CREAM: u32 = 0xF8F4ED;

/// How far the tint of the card is from white: a profile's colour, mixed with white until only
/// this much of it is left.
const TINT: f32 = 0.16;

/// The card: the profile's mark, its name, and under them what the profile has of an account.
pub(super) fn account_card(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let current = browser.profile_id;
    let name = browser.profile_name(cx);
    let card = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .px(px(12.))
        .pt(px(18.))
        .pb(px(14.))
        .rounded(px(14.))
        .text_center()
        .bg(ground(current, palette, cx))
        .child(mark(current, &name, palette, cx))
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(px(17.))
                .line_height(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        );
    if !browser.account_available() {
        return card.child(caption(
            match current {
                Some(0) => "The agent works in this profile",
                Some(_) => "This window’s profile",
                None => "This session is temporary",
            },
            palette,
        ));
    }
    if browser.signed_in_account().is_none() {
        return card
            .child(caption(
                "Sign in to get your passwords, bookmarks, and more on all your devices",
                palette,
            ))
            .child(sign_in(palette).on_click(listen(cx, |view, _, window, cx| {
                view.close_popup(window, cx);
                view.sign_in_to_sid(window, cx);
            })));
    }
    let email = browser
        .account_email()
        .unwrap_or_else(|| "Sid account".into());
    let syncs = browser.profile.preferences.account.syncs_anything();
    card.child(caption(email, palette))
        .child(sync_pill(syncs, palette).on_click(listen(cx, to_account)))
        .child(manage(palette).on_click(listen(cx, to_account)))
}

/// What both the pill and the button of the card do: the window of the account's settings.
fn to_account(
    view: &mut BrowserWindow,
    _: &gpui::ClickEvent,
    window: &mut gpui::Window,
    cx: &mut Context<BrowserWindow>,
) {
    view.close_popup(window, cx);
    view.open_builtin("sid://settings/account", window, cx);
}

/// The ground of the card: a pale tint of the profile's colour that fades down into the cream,
/// and for a profile with no colour, a guest, the grey of a tile.
fn ground(id: Option<u64>, palette: Palette, cx: &gpui::App) -> Background {
    let tokens = Tokens::of(palette.dark);
    match colour_of(id, cx) {
        Some(colour) if !palette.dark => linear_gradient(
            160.,
            linear_color_stop(rgb(paler(colour)), 0.),
            linear_color_stop(rgb(CREAM), 1.),
        ),
        _ => solid_background(tokens.tile),
    }
}

/// `colour` mixed with white until [`TINT`] of it is left.
fn paler(colour: u32) -> u32 {
    let part = |shift: u32| {
        let channel = ((colour >> shift) & 0xFF) as f32;
        (255. - (255. - channel) * TINT).round() as u32
    };
    (part(16) << 16) | (part(8) << 8) | part(0)
}

/// The mark of the profile, 64 across: a ring of the card's white round it, and a soft shadow
/// under. The ring is painted last, as a list of shadows has its first on top.
fn mark(id: Option<u64>, name: &str, palette: Palette, cx: &gpui::App) -> Div {
    let around = if palette.dark {
        Tokens::of(true).card
    } else {
        rgba(0xFFFFFFE6)
    };
    // The canvas's numbers (`0 6px 16px`), so the blur goes in as the deviation GPUI takes.
    let shadow = |color: gpui::Rgba, y: f32, blur: f32, spread: f32| BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(y)),
        blur_radius: design_tokens::blur_radius(blur),
        spread_radius: px(spread),
    };
    profile_avatar(64., 22., id, name, cx)
        .mb(px(6.))
        .shadow(vec![
            shadow(rgba(0x15110C24), 6., 16., 0.),
            shadow(around, 0., 0., 4.),
        ])
}

/// A line under the name: 13 on 18, in the second ink.
fn caption(text: impl Into<gpui::SharedString>, palette: Palette) -> Div {
    div()
        .w_full()
        .text_center()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

/// Whether sync is on, in the green of what is well, or in grey when it is off.
fn sync_pill(syncs: bool, palette: Palette) -> Stateful<Div> {
    let (ground, ink) = match (syncs, palette.dark) {
        (true, false) => (rgba(0x24BB5E29), 0x09441F),
        (true, true) => (rgba(0x24BB5E38), 0x7FE3A1),
        (false, false) => (rgba(0x15110C12), palette.muted),
        (false, true) => (rgba(0xFFFFFF1A), palette.muted),
    };
    div()
        .id("sync-status")
        .mt(px(6.))
        .h(px(24.))
        .pl(px(8.))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(radius::button(24.))
        .cursor_pointer()
        .bg(ground)
        .text_color(rgb(ink))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon("menu-sync", 12., ink))
        .child(if syncs { "Sync is on" } else { "Sync is off" })
}

/// The button to the account: white on the card, with a ring round it.
fn manage(palette: Palette) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let (ring, wash) = if palette.dark {
        (tokens.hairline_control, tokens.fill_chip)
    } else {
        (rgba(0x05365929), rgba(0xF1F1F0FF))
    };
    div()
        .id("manage-account")
        .mt(px(10.))
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(radius::button(32.))
        .cursor_pointer()
        .bg(tokens.card)
        .border_1()
        .border_color(ring)
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(lively::MEDIUM)
        .hover(move |style| style.bg(wash))
        .child("Manage your account")
}

/// The offer to sign in, on the accent.
fn sign_in(palette: Palette) -> Stateful<Div> {
    div()
        .id("sign-in-to-sid")
        .mt(px(10.))
        .h(px(32.))
        .px(px(16.))
        .flex()
        .items_center()
        .rounded(radius::button(32.))
        .cursor_pointer()
        .bg(rgb(accent(palette)))
        .text_color(rgb(0xFFFFFF))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|style| style.opacity(0.9))
        .child("Sign in to Sid")
}

#[cfg(test)]
mod tests {
    use super::paler;

    #[test]
    fn the_card_s_tint_is_the_canvas_s_pale_blue_for_its_blue() {
        // The canvas gives the profile #5B9BFF the card #E4EEFF.
        let tint = paler(0x5B9BFF);
        let channel = |shift: u32| ((tint >> shift) & 0xFF) as i32;
        assert!((channel(16) - 0xE4).abs() <= 8);
        assert!((channel(8) - 0xEE).abs() <= 8);
        assert_eq!(channel(0), 0xFF);
        assert_eq!(paler(0xFFFFFF), 0xFFFFFF);
    }
}
