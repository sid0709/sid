//! Settings > Privacy: fingerprint protection, a level of three (Off, Standard, Strong) that Sid's
//! own build of Chromium honors. On stock CEF nothing reads it, so the row says it needs Sid's
//! engine and offers no control.
//!
//! The wording is meant to be honest: the setting makes some of what a page can measure about this
//! computer noisy or alike. It is not Tor Browser, does not hide the IP address and cannot stop
//! every kind of fingerprinting.

use browser_core::FingerprintLevel;

use super::{PageSnapshot, controls::*};

/// The row for Settings > Privacy. A private or guest window has none: its protection follows
/// the profile's level, with a seed of its own for the run, and its page does not set it.
pub(super) fn fingerprint(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    protection(
        snap.preferences.web.fingerprint,
        engine_cef::sid_engine::supports(engine_cef::sid_engine::FINGERPRINT),
    )
}

/// The row of a level, with its control when the engine can protect and without when it cannot.
fn protection(level: FingerprintLevel, engine_supports: bool) -> String {
    if !engine_supports {
        return row(
            "Fingerprint protection",
            "Needs Sid's own engine build. This build of Sid is not one.",
            "",
        );
    }
    let choices: Vec<_> = FingerprintLevel::OPTIONS
        .iter()
        .map(|(_, key, label)| (*key, *label))
        .collect();
    row(
        "Fingerprint protection",
        "Adds noise to the canvas, WebGL and audio readings that pages use to recognize this computer, and reports at most 8 processor cores. Strong also limits fonts, adds the usual Chrome speech voices, and reports 4 cores and a common screen size. It does not hide your IP address, is not as strong as Tor Browser, and cannot stop every kind of fingerprinting. Pages that open afterward are covered; restart Sid to be sure.",
        &popup(
            "fingerprint",
            "privacy",
            "Fingerprint protection",
            &choices,
            level.key(),
        ),
    )
}

#[cfg(test)]
mod tests {
    use browser_core::{FingerprintLevel, Profile};

    use super::{fingerprint, protection};
    use crate::{locale::testing::drawn_in, pages::snapshot::snapshot};

    const NEEDS_ENGINE: &str = "Needs Sid&#39;s own engine build. This build of Sid is not one.";

    fn plain(guest: bool, level: FingerprintLevel) -> crate::pages::PageSnapshot {
        let mut profile = Profile::default();
        profile.preferences.web.fingerprint = level;
        snapshot(&profile, false, "", "", guest, true)
    }

    #[test]
    fn each_level_has_a_popup_with_that_level_chosen_and_the_honest_detail() {
        for (level, key, _) in FingerprintLevel::OPTIONS {
            let html = protection(level, true);
            assert!(
                html.contains("<strong>Fingerprint protection</strong>"),
                "{key}"
            );
            assert!(
                html.contains("sid://settings/apply/fingerprint?back=privacy"),
                "{key}"
            );
            assert!(
                html.contains(r#"aria-label="Fingerprint protection""#),
                "{key}"
            );
            // The three levels are the choices, in order, and the person's level is the chosen one.
            let options: Vec<_> = html.match_indices("<option value=\"").collect();
            assert_eq!(options.len(), 3, "{key}");
            for (_, other, label) in FingerprintLevel::OPTIONS {
                let chosen = format!(r#"<option value="{other}" selected>{label}</option>"#);
                let idle = format!(r#"<option value="{other}" >{label}</option>"#);
                assert_eq!(html.contains(&chosen), other == key, "{key} {other}");
                assert_eq!(html.contains(&idle), other != key, "{key} {other}");
            }
            assert!(!html.contains(NEEDS_ENGINE), "{key}");
        }
        let order = protection(FingerprintLevel::Off, true);
        let at = |value: &str| order.find(&format!(r#"<option value="{value}""#)).unwrap();
        assert!(at("off") < at("standard") && at("standard") < at("strong"));
    }

    #[test]
    fn the_detail_says_what_it_does_and_what_it_does_not() {
        let html = protection(FingerprintLevel::Standard, true);
        for words in [
            "noise",
            "canvas, WebGL and audio",
            "at most 8 processor cores",
            "Strong also limits fonts, adds the usual Chrome speech voices",
            "4 cores and a common screen size",
            "does not hide your IP address",
            "not as strong as Tor Browser",
            "cannot stop every kind of fingerprinting",
            "Pages that open afterward",
            "restart Sid to be sure",
        ] {
            assert!(html.contains(words), "{words}");
        }
    }

    #[test]
    fn without_sids_engine_the_row_says_so_and_has_no_control() {
        for level in [
            FingerprintLevel::Off,
            FingerprintLevel::Standard,
            FingerprintLevel::Strong,
        ] {
            let html = protection(level, false);
            assert!(html.contains("<strong>Fingerprint protection</strong>"));
            assert!(html.contains(NEEDS_ENGINE), "{html}");
            for control in ["<select", "<form", "<button", "apply/fingerprint"] {
                assert!(!html.contains(control), "{level:?}: {control}");
            }
            assert!(
                !html.contains("Tor Browser"),
                "no claim where nothing protects"
            );
        }
    }

    #[test]
    fn this_machine_has_no_sid_engine_so_the_page_draws_the_variant_that_needs_one() {
        let html = fingerprint(&plain(false, FingerprintLevel::Standard));
        assert!(html.contains(NEEDS_ENGINE), "{html}");
        assert!(!html.contains("<select"));
    }

    #[test]
    fn a_private_or_guest_window_has_no_row() {
        for level in [FingerprintLevel::Off, FingerprintLevel::Strong] {
            assert_eq!(fingerprint(&plain(true, level)), "");
        }
    }

    /// The sections of the Privacy page, as English, without the index the search reads (which
    /// lists the rows of a default profile in every page).
    fn privacy_page(guest: bool) -> String {
        let (html, _) = drawn_in(false, || {
            super::super::korean::render(&plain(guest, FingerprintLevel::Off), "privacy")
        });
        html.split(r#"<template id="settings-index">"#)
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_privacy_page_has_the_row_in_a_window_and_none_in_a_private_one() {
        let window = privacy_page(false);
        assert!(window.contains("<strong>Fingerprint protection</strong>"));
        assert!(!privacy_page(true).contains("Fingerprint protection"));
        // It follows the time zone, in the same card as the browser identity.
        let identity = window.find("<strong>Time zone pages see</strong>").unwrap();
        let row = window
            .find("<strong>Fingerprint protection</strong>")
            .unwrap();
        assert!(identity < row);
    }

    #[test]
    fn the_search_of_settings_lists_the_row_by_its_title() {
        let (page, _) = drawn_in(false, || {
            super::super::korean::render(&plain(false, FingerprintLevel::Off), "privacy")
        });
        let index = page
            .split(r#"<template id="settings-index">"#)
            .nth(1)
            .unwrap();
        assert!(index.contains("<strong>Fingerprint protection</strong>"));
    }

    #[test]
    fn every_word_of_the_row_has_korean_and_the_levels_read_as_a_korean_browser_would() {
        for supported in [true, false] {
            for (level, _, _) in FingerprintLevel::OPTIONS {
                let (html, missing) = drawn_in(true, || protection(level, supported));
                assert!(missing.is_empty(), "{level:?} {supported}: {missing:?}");
                assert!(html.contains("<strong>핑거프린팅 방지</strong>"), "{html}");
                assert!(!html.contains("Fingerprint protection"), "{html}");
            }
        }
        let (html, _) = drawn_in(true, || protection(FingerprintLevel::Strong, true));
        assert!(
            html.contains(r#"<option value="off" >꺼짐</option>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<option value="standard" >표준</option>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<option value="strong" selected>강력</option>"#),
            "{html}"
        );
        for words in [
            "캔버스, WebGL, 오디오",
            "최대 8개",
            "IP 주소는 숨기지 않으며",
            "Tor 브라우저만큼 강력하지 않고",
            "모든 핑거프린팅을 막을 수는 없습니다",
            "이후에 여는 페이지",
            "Sid를 다시 시작",
        ] {
            assert!(html.contains(words), "{words}");
        }
        let (html, _) = drawn_in(true, || protection(FingerprintLevel::Off, false));
        assert!(html.contains("Sid 전용 엔진 빌드가 필요합니다."), "{html}");
        assert!(!html.contains("<select"), "{html}");
    }
}
