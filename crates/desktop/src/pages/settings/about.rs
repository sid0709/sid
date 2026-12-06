use std::{
    sync::OnceLock,
    time::{Duration, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};

use super::{CEF_VERSION, CHROMIUM_VERSION, PageSnapshot, SID_VERSION, controls::*, esc};

const LOGO: &[u8] = include_bytes!("../../../../../assets/icon/AppIcon-Dark-64.png");

pub(super) fn about_sid(snap: &PageSnapshot) -> String {
    static LOGO_DATA: OnceLock<String> = OnceLock::new();
    let logo = LOGO_DATA.get_or_init(|| STANDARD.encode(LOGO));
    let identity = format!(
        r#"<div class="about-identity"><img alt="" width="64" height="64" src="data:image/png;base64,{logo}"><div><h2>Sid Browser</h2><div>Sid will make you another sid</div><p>{}</p></div></div>"#,
        phrase("Version {}", &[&SID_VERSION]).html(),
    );
    let updates = row(
        "Check for updates",
        "Check for the latest published Sid release.",
        &submit("check-updates", "check", "help", "Check"),
    ) + &update_rows(snap, crate::update::signatures_checked());
    let versions = [
        ("Chromium", CHROMIUM_VERSION),
        ("Chromium Embedded Framework", CEF_VERSION),
    ]
    .map(|(label, version)| {
        row(
            label,
            "",
            &format!(
                r#"<span class="detail about-version">{}</span>"#,
                esc(version)
            ),
        )
    })
    .concat();
    let agent = format!(
        r#"<div class="row"><div class="texts"><strong>{}</strong><span class="detail" data-user-agent></span></div></div>"#,
        Text::Words("User agent").html(),
    );
    let notices = row_link(
        "Media codecs",
        "Check which audio and video formats this build can play, such as H.264 and AAC.",
        "sid://settings/system/codecs",
    ) + &row_link(
        "Open source licenses",
        "Sid is made possible by the Chromium open source project and other open source software.",
        "sid://settings/help/credits",
    );
    card(&(identity + &updates + &versions + &agent)) + &card(&notices)
}

/// The rows about updates that follow the Check button. `signatures` is whether this build has the
/// release key, and so refuses an update that the key did not sign.
fn update_rows(snap: &PageSnapshot, signatures: bool) -> String {
    let notice = &snap.update;
    let mut rows = String::new();
    if let Some(newer) = &notice.newer {
        rows += &row(
            phrase("Sid {} is available", &[newer]),
            "A check found a release newer than this one. Choose Check to install it, or open the releases page.",
            "",
        );
    }
    if !snap.guest {
        let looks = "Looks for a newer release at most once a day, through the profile’s proxy if it has one, and only tells you here. It never downloads or installs anything by itself.";
        let detail = match notice.checked {
            Some(checked) => phrase(
                "{} Last checked {}.",
                &[
                    &crate::locale::t(looks),
                    &crate::relative::ago(UNIX_EPOCH + Duration::from_secs(checked)),
                ],
            ),
            None => Text::Words(looks),
        };
        rows += &row(
            "Check for updates automatically",
            detail,
            &switch(
                "auto-check-updates",
                "help",
                "Check for updates automatically",
                snap.preferences.auto_check_updates,
            ),
        );
    }
    rows += &row("Update signatures", signature_detail(signatures), "");
    if let Some(previous) = &notice.previous {
        rows += &row(
            "Go back to the previous version",
            phrase(
                "Sid {} was kept beside this copy when it was last updated. Going back restarts Sid and removes this version; your settings and data stay.",
                &[previous],
            ),
            &submit("go-back-version", "go", "help", "Go back"),
        );
    }
    rows
}

fn signature_detail(signatures: bool) -> &'static str {
    if signatures {
        "Sid installs an update only when its checksums are signed with Sid’s release key, and refuses one that is not."
    } else {
        "This build has no release key built in, so update signatures are not checked. An update is compared only with the checksums published beside it."
    }
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;
    use semver::Version;

    use super::*;

    fn snapshot() -> PageSnapshot {
        crate::pages::snapshot(&Profile::default(), false, "", "", false, true)
    }

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn a_build_without_the_release_key_says_signatures_are_not_checked() {
        let rows = update_rows(&snapshot(), false);
        assert!(rows.contains("Update signatures"));
        assert!(rows.contains("update signatures are not checked"), "{rows}");
        assert!(!rows.contains("refuses one that is not"));
    }

    #[test]
    fn a_build_with_the_release_key_says_unsigned_updates_are_refused() {
        let rows = update_rows(&snapshot(), true);
        assert!(rows.contains("refuses one that is not"), "{rows}");
        assert!(!rows.contains("are not checked"));
    }

    #[test]
    fn the_automatic_check_is_a_switch_that_starts_off() {
        let mut snap = snapshot();
        let rows = update_rows(&snap, false);
        assert!(rows.contains("Check for updates automatically"));
        assert!(rows.contains("sid://settings/apply/auto-check-updates?back=help"));
        assert!(rows.contains(r#"aria-checked="false""#));
        assert!(rows.contains(r#"value="on""#), "pressing it turns it on");
        snap.preferences.auto_check_updates = true;
        let rows = update_rows(&snap, false);
        assert!(rows.contains(r#"aria-checked="true""#));
        assert!(rows.contains(r#"value="off""#));
    }

    #[test]
    fn a_guest_window_has_no_profile_to_keep_the_choice_in() {
        let mut snap = snapshot();
        snap.guest = true;
        assert!(!update_rows(&snap, false).contains("automatically"));
    }

    #[test]
    fn it_says_when_it_last_looked_and_when_it_found_a_newer_release() {
        let mut snap = snapshot();
        let rows = update_rows(&snap, false);
        assert!(!rows.contains("Last checked") && !rows.contains("is available"));
        snap.update.checked = Some(1_700_000_000);
        snap.update.newer = Some(version("0.2.0"));
        let rows = update_rows(&snap, false);
        assert!(rows.contains(" Last checked "), "{rows}");
        assert!(rows.contains("Sid 0.2.0 is available"), "{rows}");
    }

    #[test]
    fn going_back_is_offered_only_when_an_update_kept_a_copy() {
        let mut snap = snapshot();
        assert!(!update_rows(&snap, false).contains("Go back"));
        snap.update.previous = Some(version("0.1.0"));
        let rows = update_rows(&snap, false);
        assert!(rows.contains("Go back to the previous version"), "{rows}");
        assert!(
            rows.contains("Sid 0.1.0 was kept beside this copy"),
            "{rows}"
        );
        assert!(rows.contains("sid://settings/apply/go-back-version?back=help"));
        assert!(rows.contains(r#"value="go""#));
    }

    #[test]
    fn the_rows_sit_between_the_check_button_and_the_engine_versions() {
        let mut snap = snapshot();
        snap.update.previous = Some(version("0.1.0"));
        let page = about_sid(&snap);
        let position = |text: &str| page.find(text).unwrap_or_else(|| panic!("no {text}"));
        let order = [
            "Check for updates",
            "Check for updates automatically",
            "Update signatures",
            "Go back to the previous version",
            "Chromium",
        ];
        for pair in order.windows(2) {
            assert!(position(pair[0]) < position(pair[1]), "{pair:?}");
        }
    }

    /// The codecs are asked about on a page of their own: a page with a script of its own is never
    /// patched in place (`inplace.js`), and About's switches are.
    #[test]
    fn a_row_leads_to_the_media_codecs_page_and_about_stays_without_a_script() {
        let page = about_sid(&snapshot());
        assert!(page.contains("Media codecs"), "{page}");
        assert!(
            page.contains(r#"href="sid://settings/system/codecs""#),
            "{page}"
        );
        assert!(!page.contains("<script"), "{page}");
    }
}
