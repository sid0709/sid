//! The proxy chip's card: the proxy, what the sites see through it, and a check again.

use std::time::{Duration, UNIX_EPOCH};

use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    app::{self, proxy::ProxyStore},
    controls::{self, Tones},
    lively::Palette,
    profile_picker::PickerMode,
    window::BrowserWindow,
};

pub(in crate::chrome::popup) fn proxy(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tones = Tones::of(palette);
    let id = browser.kind.network();
    let profile = app::directory(cx).get(id);
    let store = cx.global::<ProxyStore>();
    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .text_color(rgb(tones.ink))
        .child(
            controls::heading("network", "Proxy", tones)
                .child(div().flex_1())
                .child(
                    div().min_w_0().truncate().child(text(
                        12.,
                        tones.ink_secondary,
                        profile
                            .map(|profile| profile.name.clone())
                            .unwrap_or_default(),
                    )),
                ),
        );
    if let Some(proxy) = profile.and_then(|profile| profile.proxy.as_ref()) {
        let mut through = proxy.summary();
        if !proxy.username.is_empty() {
            through.push_str(&format!(", as {}", proxy.username));
        }
        card = card.child(text(12., tones.ink_secondary, through).truncate());
    }
    if let Some(problem) = store.problem(id) {
        card = card
            .child(text(12., tones.amber, problem.to_owned()))
            .child(text(
                11.,
                tones.ink_tertiary,
                "Pages of this profile do not load while the proxy fails: they never go out from this Mac's own address.",
            ));
    }
    if let Some(exit) = store.exit(id) {
        let checked = crate::relative::ago(UNIX_EPOCH + Duration::from_secs(exit.checked));
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(fact(
                    "Address",
                    format!("{} {}", exit.flag(), exit.seen.ip),
                    tones,
                ))
                .child(fact("Place", exit.place(), tones))
                .child(fact("Time zone", exit.seen.timezone.clone(), tones))
                .when(!exit.seen.org.is_empty(), |facts| {
                    facts.child(fact("Network", exit.seen.org.clone(), tones))
                })
                .child(fact(
                    "Checked",
                    format!("{checked}, {} ms", exit.seen.ms),
                    tones,
                )),
        );
    }
    let checking = store.checking(id);
    let check = controls::pill(
        "proxy-check",
        if checking {
            "Checking\u{2026}"
        } else {
            "Check Again"
        },
        false,
        !checking,
        tones,
    )
    .when(!checking, |pill| {
        pill.on_click(super::listen(cx, move |_, _, _, cx| {
            app::proxy::check(id, cx)
        }))
    });
    card.child(controls::divider(tones))
        .child(div().flex().justify_between().child(check).child(
            controls::pill("proxy-edit", "Edit Proxy\u{2026}", false, true, tones).on_click(
                super::listen(cx, move |view, _, window, cx| {
                    view.show_profile_picker(PickerMode::Rename(id), window, cx);
                }),
            ),
        ))
}

fn text(size: f32, color: u32, content: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.25).round()))
        .text_color(rgb(color))
        .child(content.into())
}

/// One thing the sites see, named.
fn fact(label: &'static str, value: String, tones: Tones) -> Div {
    let value = if value.is_empty() {
        "\u{2014}".to_owned()
    } else {
        value
    };
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .child(
            text(11., tones.ink_tertiary, label)
                .flex_none()
                .w(px(70.))
                .line_height(px(15.)),
        )
        .child(text(12., tones.ink, value).flex_1().min_w_0().line_clamp(2))
}
