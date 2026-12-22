//! Settings > About Sid in GPUI: Sid's mark, name and version, checking for updates (by hand and
//! once a day), how updates are signed, going back to the version kept before, the versions of
//! Chromium and CEF, and the ways to the media codecs and the open source licenses.

use std::{
    sync::{Arc, OnceLock},
    time::{Duration, UNIX_EPOCH},
};

use design_tokens::{Tokens, identity, text};
use design_ui::Value;
use gpui::{AnyElement, Context, Image, ImageFormat, SharedString, div, img, prelude::*};

use super::{
    Look,
    parts::{button, card, link_row, plain, row},
    wire::{go, set, switch_row},
};
use crate::{
    locale::{phrase, t},
    pages::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION},
    window::BrowserWindow,
};

/// Sid's icon, as the page shows it.
const ICON: &[u8] = include_bytes!("../../../../../assets/icon/AppIcon-Dark-64.png");

/// Sid's icon, name, words and version, as the page's head of About shows them.
fn identity(tk: Tokens) -> AnyElement {
    static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    let image = IMAGE.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, ICON.to_vec())));
    let line = |words: SharedString, step: text::Step| {
        div()
            .text_size(step.size)
            .line_height(step.line_height)
            .child(words)
    };
    div()
        .flex()
        .items_center()
        .gap(identity::GAP)
        .px(identity::PAD_X)
        .py(identity::PAD_Y)
        .child(
            img(image.clone())
                .flex_none()
                .size(identity::ICON)
                .rounded(identity::ICON_RADIUS),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    line("Sid Browser".into(), text::LEAD)
                        .font_weight(text::BOLD)
                        .text_color(tk.ink),
                )
                .child(
                    line("Sid will make you another sid".into(), text::LEAD)
                        .font_weight(text::BOLD)
                        .text_color(tk.link),
                )
                .child(
                    line(phrase("Version {}", &[&SID_VERSION]).into(), text::BODY)
                        .text_color(tk.ink_secondary),
                ),
        )
        .into_any_element()
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = vec![
        identity(tk),
        row(
            tk,
            medium,
            t("Check for updates"),
            Some(t("Check for the latest published Sid release.").into()),
            vec![
                button(
                    tk,
                    medium,
                    "check-updates",
                    t("Check"),
                    set(cx, "check-updates", "check"),
                )
                .into_any_element(),
            ],
        ),
    ];
    let notice = &snap.update;
    if let Some(ready) = &notice.ready {
        rows.push(row(
            tk,
            medium,
            phrase("Sid {} is ready", &[ready]),
            Some(t("It is downloaded and checked. Sid puts it in place when you quit, and opens as the new version the next time.").into()),
            Vec::new(),
        ));
    } else if let Some(newer) = &notice.newer {
        rows.push(row(
            tk,
            medium,
            phrase("Sid {} is available", &[newer]),
            Some(t("A check found a release newer than this one. Choose Check to install it, or open the releases page.").into()),
            Vec::new(),
        ));
    }
    if !snap.guest {
        let looks = "Looks for a newer release when Sid starts and every few hours after that, through the profile’s proxy if it has one, downloads and checks it, and puts it in place when you quit Sid. Nothing is asked.";
        let detail: SharedString = match notice.checked {
            Some(checked) => phrase(
                "{} Last checked {}.",
                &[
                    &t(looks),
                    &crate::relative::ago(UNIX_EPOCH + Duration::from_secs(checked)),
                ],
            )
            .into(),
            None => t(looks).into(),
        };
        rows.push(switch_row(
            look,
            cx,
            "auto-check-updates",
            ("Update Sid automatically", Some(detail)),
            snap.preferences.auto_updates(),
        ));
    }
    let signed = if crate::update::signatures_checked() {
        "Sid installs an update only when its checksums are signed with Sid’s release key, and refuses one that is not."
    } else {
        "This build has no release key built in, so update signatures are not checked. An update is compared only with the checksums published beside it."
    };
    rows.push(row(
        tk,
        medium,
        t("Update signatures"),
        Some(t(signed).into()),
        Vec::new(),
    ));
    if let Some(previous) = &notice.previous {
        rows.push(row(
            tk,
            medium,
            t("Go back to the previous version"),
            Some(phrase("Sid {} was kept beside this copy when it was last updated. Going back restarts Sid and removes this version; your settings and data stay.", &[previous]).into()),
            vec![button(tk, medium, "go-back-version", t("Go back"), set(cx, "go-back-version", "go")).into_any_element()],
        ));
    }
    for (label, version) in [
        ("Chromium", CHROMIUM_VERSION),
        ("Chromium Embedded Framework", CEF_VERSION),
    ] {
        rows.push(row(
            tk,
            medium,
            label,
            None,
            vec![Value::new(plain(tk), version).into_any_element()],
        ));
    }
    let notices = vec![
        link_row(
            tk,
            medium,
            "about-codecs",
            (
                t("Media codecs").into(),
                Some(t("Check which audio and video formats this build can play, such as H.264 and AAC.").into()),
            ),
            None,
            go(cx, "sid://settings/system/codecs"),
        ),
        link_row(
            tk,
            medium,
            "about-credits",
            (
                t("Open source licenses").into(),
                Some(t("Sid is made possible by the Chromium open source project and other open source software.").into()),
            ),
            None,
            go(cx, "sid://settings/help/credits"),
        ),
    ];
    vec![
        card(tk, rows).into_any_element(),
        card(tk, notices).into_any_element(),
    ]
}
