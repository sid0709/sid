//! Settings > Tor Window: what a Tor window is and is not, whether Sid has a Tor to start, the
//! download of the official one (after the person agrees), and where Tor stands.

use tor_host::release;

use super::{PageSnapshot, controls::*};
use crate::{
    app::tor::{Check, Install, Status, View, stage},
    locale::{phrase, t},
};

const BACK: &str = "tor";

pub(super) fn page(snap: &PageSnapshot) -> String {
    page_for(snap, &crate::app::tor::published())
}

fn page_for(snap: &PageSnapshot, view: &View) -> String {
    let mut rows = String::new();
    if snap.guest {
        rows.push_str(&row(
            "Tor windows open from a regular window",
            "Open Settings in a regular window to open one.",
            "",
        ));
    } else {
        rows.push_str(&row(
            "New Tor window",
            "A private window whose traffic goes through Tor. It opens when Tor is ready to carry it.",
            &submit("tor-open", "open", BACK, "Open"),
        ));
        rows.push_str(&status_row(&view.status));
        rows.push_str(&check_row(view));
        rows.push_str(&program_row(view));
    }
    group(
        "Tor window",
        "A Tor window is a private window whose traffic goes through Tor, so the sites you visit see Tor's address and not yours. It is not Tor Browser. It does not hide what your browser tells every site about itself (its version, screen, fonts, language and settings), so a site can tell that it is Sid and may recognize it again. Do not use it to sign in to accounts that know who you are.",
        &rows,
    ) + &group(
        "What a Tor window does",
        "",
        &[
            row(
                "Goes through Tor",
                "All of the window's page traffic goes out through Tor. Tor looks up the names of sites, not this computer. While Tor is not ready the window has no way out at all.",
                "",
            ),
            row(
                "Cannot leak around Tor",
                "WebRTC is limited to what goes through Tor, QUIC and other UDP are not used, and the window looks nothing up ahead of time.",
                "",
            ),
            row(
                "Keeps nothing",
                "No history, saved passwords, cards or addresses, no extensions and no third-party cookies. Cookies and site data go when the last Tor window closes.",
                "",
            ),
            row(
                "Opens onion addresses",
                "Addresses that end in .onion open, since Tor handles them.",
                "",
            ),
            row(
                "Does not hide that it is Sid",
                "Sites can see which browser it is, the size of the screen, the fonts and the language. People who use Tor Browser look alike to sites; people who use this window do not.",
                "",
            ),
        ]
        .concat(),
    ) + &group(
        "How to tell that Tor works",
        "",
        &[
            row(
                "Connecting",
                "Tor first reaches a relay, downloads the signed list of the network's relays, reads what they offer, and builds an encrypted path through three of them. The bar of a Tor window fills as it goes, and nothing the window loads leaves this computer before it is done.",
                "",
            ),
            row(
                "Checked by Sid",
                "As soon as Tor is connected, Sid asks the Tor Project's check.torproject.org, through Tor, whether the request came from the Tor network. The answer, with the address sites see, shows in the bar and on the Tor window's start page.",
                "",
            ),
            row(
                "See it yourself",
                "In a Tor window, press Test in a page: check.torproject.org should say that the browser is configured to use Tor. The same page in a regular window says that you are not using Tor, and shows your own address.",
                "",
            ),
        ]
        .concat(),
    ) + &group(
        "Where Tor comes from",
        "Tor is the program on this computer, or the official Tor Expert Bundle that Sid downloaded after you agreed. Nothing is installed that was not signed by the Tor Project.",
        &[
            row("Download from", data(release::BASE_URL), ""),
            row(
                "Signed by",
                phrase(
                    "Tor Browser Developers, {}",
                    &[&fingerprint_groups(release::SIGNING_FINGERPRINT)],
                ),
                "",
            ),
        ]
        .concat(),
    )
}

/// A fingerprint in groups of four, as the Tor Project writes it.
fn fingerprint_groups(fingerprint: &str) -> String {
    fingerprint
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn status_row(status: &Status) -> String {
    match status {
        Status::Off => String::new(),
        Status::Starting => row("Tor", "Starting Tor…", ""),
        Status::Connecting { percent, .. } => {
            let step = stage::step(*percent);
            format!(
                r#"<div class="row" style="display:block">{}<div style="margin-top:8px;height:6px;border-radius:3px;background:rgba(127,127,127,.25)"><div style="width:{percent}%;height:100%;border-radius:3px;background:#a678ff"></div></div></div>"#,
                description(
                    "Tor",
                    phrase(
                        "Connecting to Tor… {}% · Step {} of 4: {}",
                        &[percent, &(step + 1), &t(stage::STEPS[step])],
                    ),
                ),
            )
        }
        Status::Ready => row("Tor", "Connected. Tor window traffic goes through Tor.", ""),
        Status::Failed(why) => row(
            "Tor could not start",
            data(why),
            &submit("tor-retry", "retry", BACK, "Try again"),
        ),
    }
}

/// What the Tor Project's check service saw, while Tor is connected or the check is asked.
fn check_row(view: &View) -> String {
    let Some((said, _)) = crate::window::tor::check_line(&view.check) else {
        return String::new();
    };
    let again = if matches!(view.status, Status::Ready) && !matches!(view.check, Check::Checking) {
        submit("tor-check", "check", BACK, "Check again")
    } else {
        String::new()
    };
    format!(
        r#"<div class="row">{}{again}</div>"#,
        description("Checked through Tor", data(&said))
    )
}

fn program_row(view: &View) -> String {
    let installing = match &view.install {
        Install::Idle => String::new(),
        Install::Working(note) => row("Installing Tor", data(note), ""),
        Install::Failed(why) => row("Tor was not installed", data(why), ""),
        Install::Done(version) => row("Tor was installed", phrase("Version {}", &[version]), ""),
    };
    let working = matches!(view.install, Install::Working(_));
    let program = match &view.found {
        Some((_, version)) if view.built_in => row(
            "Tor on this computer",
            phrase("Built into Sid: Tor {}", &[version]),
            "",
        ),
        Some((path, version)) => row(
            "Tor on this computer",
            phrase("Tor {} at {}", &[version, path]),
            "",
        ),
        None if view.supported && !working => row(
            "Tor on this computer",
            "Sid found no Tor. It can download the official Tor Expert Bundle (about 20 MB) and check that the Tor Project signed it.",
            &confirm(
                "tor-install",
                "install",
                BACK,
                "Download Tor",
                "Download the Tor Expert Bundle? This computer connects to dist.torproject.org and keys.openpgp.org directly for it, not through Tor and not through a proxy. Sid checks that the list of hashes is signed by the Tor Browser Developers key before it installs anything, and installs it in its own folder.",
            ),
        ),
        None if view.supported => String::new(),
        None => row(
            "Tor on this computer",
            "Sid found no Tor, and the Tor Project makes no bundle for this computer. Install Tor yourself and open this page again.",
            "",
        ),
    };
    program + &installing
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::*;

    fn snapshot(guest: bool) -> PageSnapshot {
        crate::pages::snapshot::snapshot(&Profile::default(), false, "Me", "", guest, true)
    }

    fn view() -> View {
        View {
            found: None,
            status: Status::Off,
            install: Install::Idle,
            supported: true,
            built_in: false,
            check: Check::Idle,
        }
    }

    #[test]
    fn the_page_says_in_plain_words_that_it_is_not_tor_browser() {
        let html = page_for(&snapshot(false), &view());
        assert!(html.contains("It is not Tor Browser."), "{html}");
        assert!(html.contains("recognize it again"), "{html}");
        assert!(html.contains("Does not hide that it is Sid"), "{html}");
        assert!(html.contains("Opens onion addresses"), "{html}");
    }

    #[test]
    fn with_no_tor_the_download_is_offered_behind_a_question_that_names_where_it_goes() {
        let html = page_for(&snapshot(false), &view());
        assert!(html.contains("tor-install"), "{html}");
        assert!(html.contains("dist.torproject.org"), "{html}");
        assert!(html.contains("keys.openpgp.org"), "{html}");
        assert!(
            html.contains("EF6E 286D DA85 EA2A 4BA7 DE68 4E2C 6E87 9329 8290"),
            "{html}"
        );
    }

    #[test]
    fn with_a_tor_found_the_page_names_it_and_offers_no_download() {
        let found = View {
            found: Some(("/opt/homebrew/bin/tor".into(), "0.4.8".into())),
            ..view()
        };
        let html = page_for(&snapshot(false), &found);
        assert!(
            html.contains("Tor 0.4.8 at /opt/homebrew/bin/tor"),
            "{html}"
        );
        assert!(!html.contains("tor-install"), "{html}");
    }

    #[test]
    fn where_tor_stands_is_shown_and_a_failure_can_be_tried_again() {
        let connecting = View {
            status: Status::Connecting {
                percent: 45,
                summary: "Loading relay descriptors".into(),
            },
            ..view()
        };
        let html = page_for(&snapshot(false), &connecting);
        assert!(
            html.contains("Connecting to Tor… 45% · Step 3 of 4: Learn about the relays"),
            "{html}"
        );
        assert!(html.contains("width:45%"), "{html}");
        let failed = View {
            status: Status::Failed("Could not bind <port>".into()),
            ..view()
        };
        let html = page_for(&snapshot(false), &failed);
        assert!(html.contains("tor-retry"), "{html}");
        assert!(html.contains("Could not bind &lt;port&gt;"), "{html}");
    }

    #[test]
    fn a_download_in_progress_hides_the_button_and_says_what_it_does() {
        let working = View {
            install: Install::Working("Checking the signature"),
            ..view()
        };
        let html = page_for(&snapshot(false), &working);
        assert!(!html.contains("tor-install"), "{html}");
        assert!(html.contains("Checking the signature"), "{html}");
        let failed = View {
            install: Install::Failed("The download did not pass the check".into()),
            ..view()
        };
        assert!(page_for(&snapshot(false), &failed).contains("Tor was not installed"));
    }

    #[test]
    fn a_private_window_opens_no_tor_window_from_here() {
        let html = page_for(&snapshot(true), &view());
        assert!(!html.contains("tor-open"), "{html}");
        assert!(
            html.contains("Tor windows open from a regular window"),
            "{html}"
        );
    }

    #[test]
    fn the_page_is_in_korean_for_every_part_of_it() {
        for view in [
            view(),
            View {
                found: Some(("/usr/bin/tor".into(), "0.4.8".into())),
                status: Status::Ready,
                install: Install::Done("16.0.3".into()),
                supported: true,
                built_in: true,
                check: Check::Through("185.220.101.4".into()),
            },
            View {
                status: Status::Failed("x".into()),
                install: Install::Failed("y".into()),
                supported: false,
                ..view()
            },
            View {
                status: Status::Starting,
                install: Install::Working("Downloading Tor"),
                ..view()
            },
        ] {
            let snap = snapshot(false);
            let (html, missing) = crate::locale::testing::drawn_in(true, || page_for(&snap, &view));
            assert!(missing.is_empty(), "no Korean for: {missing:?}");
            assert!(html.contains("Tor 창") || html.contains("토르"), "{html}");
        }
        let (_, missing) =
            crate::locale::testing::drawn_in(true, || page_for(&snapshot(true), &view()));
        assert!(missing.is_empty(), "no Korean for: {missing:?}");
    }
}
