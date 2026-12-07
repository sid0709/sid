//! The shield's card: the site, its switch, what the blocker stopped on the page, and the
//! way to Settings.

use gpui::{Context, Div, FontWeight, div, prelude::*, px, relative, rgb};

use crate::{
    app,
    controls::{self, Tones},
    lively::Palette,
    window::BrowserWindow,
};

pub(in crate::chrome::popup) fn shields(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tones = Tones::of(palette);
    let rules = app::shields::rules(cx);
    let address = browser.tabs.active().map_or("", |tab| tab.address.as_str());
    let site = browser_core::shield_host(address);
    let profile_blocks = browser.profile_blocks_ads(cx);
    let blocking = browser.blocks_on_page(cx);
    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .text_color(rgb(tones.ink))
        .child(controls::heading("shield-lefthalf", "Shields", tones));
    match site {
        Some(site) => {
            let on = !rules.allows(address);
            card = card.child(site_switch(
                site,
                on,
                rules.enabled && profile_blocks,
                tones,
                cx,
            ));
            if blocking {
                card = card.child(stopped(browser, tones));
            }
        }
        None => {
            card = card.child(secondary("Nothing to block on this page.", tones));
        }
    }
    if !rules.enabled {
        let turn_on =
            controls::mac_button("shields-turn-on", "Turn On", tones)
                .on_click(super::listen(cx, |view, _, _, cx| {
                    view.turn_blocking_on(cx)
                }));
        card = card.child(note(
            "Blocking is off for every site.",
            Some(turn_on.into_any_element()),
            tones,
        ));
    } else if !profile_blocks {
        card = card.child(note(
            "This profile does not block ads and trackers. Change it in the profile's settings.",
            None,
            tones,
        ));
    } else {
        let status = engine_cef::shields::status();
        if !status.ready {
            card = card.child(note(
                if status.updating {
                    "The lists are being downloaded\u{2026}"
                } else {
                    "The lists are not downloaded yet."
                },
                None,
                tones,
            ));
        }
    }
    card.child(controls::divider(tones)).child(
        controls::row_button(
            "shields-settings",
            "gear",
            "Shields Settings\u{2026}",
            tones,
        )
        .on_click(super::listen(cx, |view, _, window, cx| {
            view.close_popup(window, cx);
            view.open_builtin(
                "sid://settings/privacy?find=Block+ads+and+trackers",
                window,
                cx,
            );
        })),
    )
}

/// "Block ads and trackers on example.org", and its switch.
fn site_switch(
    site: String,
    on: bool,
    enabled: bool,
    tones: Tones,
    cx: &Context<BrowserWindow>,
) -> Div {
    let label = div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .child("Block ads and trackers"),
        )
        .child(
            div()
                .truncate()
                .text_size(px(12.))
                .line_height(px(15.))
                .text_color(rgb(tones.ink_secondary))
                .child(format!("on {site}")),
        );
    let switch = controls::switch("shields-site", on, enabled, tones).when(enabled, |switch| {
        switch.on_click(super::listen(cx, move |view, _, _, cx| {
            view.set_site_blocking(&site, !on, cx)
        }))
    });
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(label)
        .child(switch)
}

/// What the blocker stopped on this page: the count large, its share of the page's
/// requests, and a bar of that share.
fn stopped(browser: &BrowserWindow, tones: Tones) -> Div {
    let (blocked, requests) = browser
        .tabs
        .active()
        .map_or((0, 0), |tab| browser.engine.shield_counts(tab.id));
    let made = requests.max(blocked);
    let share = if made > 0 {
        blocked as f32 / made as f32
    } else {
        0.
    };
    let share_of_page = if made > 0 {
        format!(
            "{} of {} requests on this page ({}%)",
            grouped(blocked),
            grouped(made),
            (share * 100.).round()
        )
    } else {
        "No requests on this page yet".into()
    };
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(12.))
        .bg(controls::faded(tones.ink, 0x0d))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .font(controls::rounded_digits(FontWeight::SEMIBOLD))
                        .text_size(px(28.))
                        .line_height(px(33.))
                        .text_color(rgb(if blocked > 0 { tones.mint } else { tones.ink }))
                        .child(grouped(blocked)),
                )
                .child(
                    // Raised to the count's baseline.
                    div().pb(px(3.)).child(secondary(
                        if blocked == 1 {
                            "ad or tracker blocked"
                        } else {
                            "ads and trackers blocked"
                        },
                        tones,
                    )),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(rgb(tones.hairline))
                .child(
                    div()
                        .h_full()
                        .w(relative(share))
                        .rounded_full()
                        .bg(rgb(tones.mint)),
                ),
        )
        .child(secondary(share_of_page, tones).font(controls::digits(FontWeight::NORMAL)))
}

fn secondary(text: impl Into<gpui::SharedString>, tones: Tones) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(15.))
        .text_color(rgb(tones.ink_secondary))
        .child(text.into())
}

/// A thing to know, on a wash of the accent, with what can be done about it.
fn note(text: &'static str, action: Option<gpui::AnyElement>, tones: Tones) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .p(px(8.))
        .rounded(px(12.))
        .bg(controls::faded(tones.accent, 0x1f))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .line_height(px(15.))
                .child(text),
        )
        .children(action)
}

/// A count with its thousands apart: 12,345.
fn grouped(count: u32) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn counts_keep_their_thousands_apart() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
