//! Settings > Performance > Resource limits in GPUI: a slower network and processor for the
//! profile's pages, how soon a hidden tab sleeps, and a cap on the memory of page scripts, behind
//! a sheet that warns. Its rows, words and changes are the page's (`pages/settings/limits.rs`).

use browser_core::{CPU_SLOWDOWNS, JS_HEAP_CHOICES_MB, NetworkPreset, SLEEP_MINUTES};
use design_tokens::text;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::{
    Look,
    choices::{Choice, chips},
    forms::sheet,
    parts::{button, card as cards, link_row, row},
    wire::{chips_row, close_sheet, form_row, go, open_sheet, set_and_close},
};
use crate::{
    locale::t,
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that sets the cap on script memory.
pub(super) const HEAP_SHEET: &str = "js-heap-limit";

pub(super) fn card(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let prefs = &snap.preferences.performance;
    let (tk, medium) = (look.tk, look.medium);
    let networks = NetworkPreset::OPTIONS.map(|(_, key, label)| (key, label));
    let mut rows = vec![chips_row(
        look,
        cx,
        "network-limit",
        (
            "Network speed",
            Some(t("Slows the network of every page of this profile, private windows included, to see how a site loads on a poor connection. It never cuts the network off.").into()),
        ),
        &networks,
        prefs.network.key(),
        false,
    )];
    if prefs.network == NetworkPreset::Custom {
        let custom = prefs.custom_network;
        let form = SettingsForm {
            id: "network-custom".into(),
            key: "network-custom",
            fixed: Vec::new(),
            fields: vec![
                ("down", custom.download_kbps.to_string().into()),
                ("up", custom.upload_kbps.to_string().into()),
                ("latency", custom.latency_ms.to_string().into()),
            ],
        };
        rows.push(form_row(
            look,
            cx,
            (
                "Custom network",
                Some(t("Download and upload in kilobits a second, and how long each request waits before it starts, in milliseconds.").into()),
            ),
            &form,
            &[
                ("down", t("Download (kbit/s)"), px(110.)),
                ("up", t("Upload (kbit/s)"), px(110.)),
                ("latency", t("Delay (ms)"), px(90.)),
            ],
            "Apply",
        ));
    }
    let rates = CPU_SLOWDOWNS.map(|rate| (rate_key(rate), rate_label(rate)));
    rows.push(chips_row(
        look,
        cx,
        "cpu-limit",
        (
            "Processor speed",
            Some(t("Slows the processor of every page of this profile, to see how a site runs on an older phone or computer.").into()),
        ),
        &rates,
        &prefs.cpu_slowdown.to_string(),
        false,
    ));
    let sleeps = SLEEP_MINUTES.map(|minutes| (sleep_key(minutes), sleep_label(minutes)));
    rows.push(chips_row(
        look,
        cx,
        "sleep-tabs",
        (
            "Put inactive tabs to sleep",
            Some(t("Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded. With Discard inactive tabs, the shorter time decides.").into()),
        ),
        &sleeps,
        &prefs.sleep_after_minutes.to_string(),
        false,
    ));
    if !snap.guest {
        let megabytes = snap.js_heap_limit_mb;
        let current: SharedString = if megabytes == 0 {
            t("Default").into()
        } else {
            format!("{megabytes} MB").into()
        };
        let shown = div()
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(tk.ink_secondary)
            .child(current);
        let change = button(
            tk,
            medium,
            "js-heap-change",
            t("Change"),
            open_sheet(cx, HEAP_SHEET),
        );
        rows.push(row(
            tk,
            medium,
            t("Script memory limit"),
            Some(t("The most memory the scripts of one page may use. It applies to every profile and window from the next start of Sid.").into()),
            vec![shown.into_any_element(), change.into_any_element()],
        ));
        rows.push(link_row(
            tk,
            medium,
            "performance-task-manager",
            (
                t("Task manager").into(),
                Some(
                    t("See what each tab and part of Sid is using right now, and end a process.")
                        .into(),
                ),
            ),
            None,
            go(cx, "sid://settings/system/tasks"),
        ));
    }
    cards(tk, rows).into_any_element()
}

/// The sheet over Performance that sets the cap: its warning, then a choice that is made as it is
/// pressed.
pub(super) fn heap_sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let key = megabytes_key(snap.js_heap_limit_mb);
    let choices = JS_HEAP_CHOICES_MB
        .iter()
        .map(|&megabytes| {
            let value = megabytes_key(megabytes);
            Choice {
                label: t(heap_label(megabytes)).into(),
                chosen: value == key,
                press: set_and_close(cx, "js-heap-limit", value),
            }
        })
        .collect();
    let choice = div().flex().child(chips(
        look.tk,
        look.medium,
        "js-heap-choices".into(),
        choices,
        false,
    ));
    let cancel = button(
        look.tk,
        look.medium,
        "sheet-cancel",
        t("Cancel"),
        close_sheet(cx),
    );
    sheet(
        look.tk,
        (
            t("Script memory limit").into(),
            Some(t("A page that needs more memory than the limit stops working and shows a crash page, and a limit that is too small can break sites. It applies to every profile and window, and takes effect when Sid starts again. Leave it on Default unless you are testing.").into()),
        ),
        vec![choice.into_any_element()],
        vec![cancel.into_any_element()],
    )
    .into_any_element()
}

fn rate_key(rate: u8) -> &'static str {
    match rate {
        1 => "1",
        2 => "2",
        4 => "4",
        6 => "6",
        _ => "20",
    }
}

fn rate_label(rate: u8) -> &'static str {
    match rate {
        1 => "Off",
        2 => "2× slower",
        4 => "4× slower",
        6 => "6× slower",
        _ => "20× slower",
    }
}

fn sleep_key(minutes: u16) -> &'static str {
    match minutes {
        0 => "0",
        5 => "5",
        15 => "15",
        30 => "30",
        _ => "60",
    }
}

fn sleep_label(minutes: u16) -> &'static str {
    match minutes {
        0 => "Never",
        5 => "After 5 minutes",
        15 => "After 15 minutes",
        30 => "After 30 minutes",
        _ => "After 1 hour",
    }
}

fn megabytes_key(megabytes: u32) -> &'static str {
    match megabytes {
        0 => "0",
        512 => "512",
        1024 => "1024",
        2048 => "2048",
        4096 => "4096",
        _ => "",
    }
}

fn heap_label(megabytes: u32) -> &'static str {
    match megabytes {
        0 => "Default",
        512 => "512 MB",
        1024 => "1 GB",
        2048 => "2 GB",
        _ => "4 GB",
    }
}
