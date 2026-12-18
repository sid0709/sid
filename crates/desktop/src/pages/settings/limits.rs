//! Settings > Performance > Resource limits: a slower network and processor for the profile's
//! pages (to see how a site does on a poor connection or a weak phone), how soon a hidden tab
//! goes to sleep, and a cap on the memory of page scripts.

use browser_core::{
    CPU_SLOWDOWNS, JS_HEAP_CHOICES_MB, NetworkPreset, PerformancePreferences, SLEEP_MINUTES,
};

use super::{PageSnapshot, controls::*};

const BACK: &str = "performance";

pub(super) fn page(snap: &PageSnapshot) -> String {
    let prefs = &snap.preferences.performance;
    let mut rows = row(
        "Network speed",
        "Slows the network of every page of this profile, private windows included, to see how a site loads on a poor connection. It never cuts the network off.",
        &segment(
            "network-limit",
            BACK,
            "Network speed",
            &NetworkPreset::OPTIONS.map(|(_, key, label)| (key, label)),
            prefs.network.key(),
            false,
        ),
    );
    if prefs.network == NetworkPreset::Custom {
        rows.push_str(&custom_network(prefs));
    }
    rows.push_str(&row(
        "Processor speed",
        "Slows the processor of every page of this profile, to see how a site runs on an older phone or computer.",
        &segment(
            "cpu-limit",
            BACK,
            "Processor speed",
            &CPU_SLOWDOWNS.map(|rate| (rate_key(rate), rate_label(rate))),
            &prefs.cpu_slowdown.to_string(),
            false,
        ),
    ));
    rows.push_str(&row(
        "Put inactive tabs to sleep",
        "Sid frees the page of a tab that has been hidden for this long and loads it again when the tab is opened. Pinned tabs, playing media and kept-active sites stay loaded. With Discard inactive tabs, the shorter time decides.",
        &segment(
            "sleep-tabs",
            BACK,
            "Put inactive tabs to sleep",
            &SLEEP_MINUTES.map(|minutes| (sleep_key(minutes), sleep_label(minutes))),
            &prefs.sleep_after_minutes.to_string(),
            false,
        ),
    ));
    if !snap.guest {
        rows.push_str(&script_memory(snap.js_heap_limit_mb));
        rows.push_str(&row_link(
            "Task manager",
            "See what each tab and part of Sid is using right now, and end a process.",
            "sid://settings/system/tasks",
        ));
    }
    card(&rows)
}

/// The three numbers of a custom network, and the button that applies them.
fn custom_network(prefs: &PerformancePreferences) -> String {
    let custom = prefs.custom_network;
    let fields = [
        input(
            "down",
            "Download speed in kilobits a second",
            &custom.download_kbps.to_string(),
            "Download (kbit/s)",
        ),
        input(
            "up",
            "Upload speed in kilobits a second",
            &custom.upload_kbps.to_string(),
            "Upload (kbit/s)",
        ),
        input(
            "latency",
            "Delay of each request in milliseconds",
            &custom.latency_ms.to_string(),
            "Delay (ms)",
        ),
    ]
    .concat();
    row(
        "Custom network",
        "Download and upload in kilobits a second, and how long each request waits before it starts, in milliseconds.",
        &form("network-custom", BACK, &fields, "Apply"),
    )
}

/// The cap on the memory of page scripts, behind a warning: a page that needs more than it
/// gets stops working.
fn script_memory(megabytes: u32) -> String {
    let choices =
        JS_HEAP_CHOICES_MB.map(|megabytes| (megabytes_key(megabytes), heap_label(megabytes)));
    let key = megabytes_key(megabytes);
    let key = if choices.iter().any(|(choice, _)| *choice == key) {
        key
    } else {
        // A cap set by hand in the preferences file: the nearest button shows nothing selected.
        ""
    };
    let current = if megabytes == 0 {
        Text::Words("Default")
    } else {
        format!("{megabytes} MB").into_text()
    };
    let edit = format!(
        r#"<form method="post" action="{}"><!--sid-form-token-->{}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        super::esc(&action("js-heap-limit", BACK)),
        select("value", "Script memory limit", &choices, key),
        cancel_button(),
        super::esc(crate::locale::t("Save")),
    );
    row(
        "Script memory limit",
        "The most memory the scripts of one page may use. It applies to every profile and window from the next start of Sid.",
        &format!(
            r#"<div class="form-controls"><span class="detail">{}</span>{}</div>"#,
            current.html(),
            sheet(
                "Change",
                "Script memory limit",
                "A page that needs more memory than the limit stops working and shows a crash page, and a limit that is too small can break sites. It applies to every profile and window, and takes effect when Sid starts again. Leave it on Default unless you are testing.",
                &edit,
                None,
            ),
        ),
    )
}

pub(crate) fn rate_key(rate: u8) -> &'static str {
    match rate {
        1 => "1",
        2 => "2",
        4 => "4",
        6 => "6",
        _ => "20",
    }
}

pub(crate) fn rate_label(rate: u8) -> &'static str {
    match rate {
        1 => "Off",
        2 => "2× slower",
        4 => "4× slower",
        6 => "6× slower",
        _ => "20× slower",
    }
}

pub(crate) fn sleep_key(minutes: u16) -> &'static str {
    match minutes {
        0 => "0",
        5 => "5",
        15 => "15",
        30 => "30",
        _ => "60",
    }
}

pub(crate) fn sleep_label(minutes: u16) -> &'static str {
    match minutes {
        0 => "Never",
        5 => "After 5 minutes",
        15 => "After 15 minutes",
        30 => "After 30 minutes",
        _ => "After 1 hour",
    }
}

pub(crate) fn megabytes_key(megabytes: u32) -> &'static str {
    match megabytes {
        0 => "0",
        512 => "512",
        1024 => "1024",
        2048 => "2048",
        4096 => "4096",
        _ => "",
    }
}

pub(crate) fn heap_label(megabytes: u32) -> &'static str {
    match megabytes {
        0 => "Default",
        512 => "512 MB",
        1024 => "1 GB",
        2048 => "2 GB",
        _ => "4 GB",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap() -> PageSnapshot {
        super::super::super::snapshot(
            &browser_core::Profile::default(),
            false,
            "",
            "",
            false,
            true,
        )
    }

    #[test]
    fn the_card_offers_every_limit_and_marks_the_chosen_one() {
        let mut snap = snap();
        let html = page(&snap);
        for key in ["network-limit", "cpu-limit", "sleep-tabs", "js-heap-limit"] {
            assert!(html.contains(&format!("apply/{key}?")), "{key}");
        }
        // Nothing is limited at first: the Off buttons are the pressed ones.
        assert_eq!(html.matches(r#"aria-pressed="true""#).count(), 3);
        assert!(!html.contains("network-custom"));
        snap.preferences.performance.network = NetworkPreset::Custom;
        snap.preferences.performance.cpu_slowdown = 4;
        let html = page(&snap);
        assert!(html.contains("apply/network-custom?"));
        assert!(html.contains(r#"name="down""#) && html.contains(r#"value="1600""#));
        assert!(html.contains("4× slower"));
    }

    #[test]
    fn a_guest_window_does_not_offer_the_cap_that_is_for_every_window() {
        let mut snap = snap();
        snap.guest = true;
        assert!(!page(&snap).contains("js-heap-limit"));
    }

    #[test]
    fn the_cap_is_behind_a_warning_and_shows_what_is_set() {
        let mut snap = snap();
        let html = page(&snap);
        assert!(html.contains("stops working"));
        assert!(html.contains("Default"));
        snap.js_heap_limit_mb = 2048;
        let html = page(&snap);
        assert!(html.contains("2048 MB"));
        assert!(html.contains(r#"value="2048" selected"#));
    }
}
