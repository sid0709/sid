//! Settings > Tor Window in GPUI: opening a Tor window, how Tor is (its connection, its check,
//! the program on this computer and installing it), what a Tor window does, how to tell that Tor
//! works, and where Tor comes from; and Settings > Reset Settings. Their rows, words and changes are
//! the page's (`pages/settings/tor.rs`, `pages/settings/system.rs`).

use design_ui::Progress;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use tor_host::release;

use super::{
    Look,
    parts::{button, card, group, plain, row},
    wire::{button_row, confirm_sheet, open_sheet, set},
};
use crate::{
    app::tor::{Check, Install, Status, View, stage},
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// The question before the Tor Expert Bundle is downloaded.
const INSTALL: &str = "tor-install";
/// The question before the profile's settings go back to their defaults.
const RESET: &str = "reset";

/// Rows with words only, each a title and what it says.
fn said(look: &Look, rows: &[(&'static str, &'static str)]) -> Vec<AnyElement> {
    rows.iter()
        .map(|&(title, detail)| {
            row(
                look.tk,
                look.medium,
                t(title),
                Some(t(detail).into()),
                Vec::new(),
            )
        })
        .collect()
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let view = crate::app::tor::published();
    let mut rows = Vec::new();
    if snap.guest {
        rows.extend(said(
            look,
            &[(
                "Tor windows open from a regular window",
                "Open Settings in a regular window to open one.",
            )],
        ));
    } else {
        rows.push(button_row(
            look,
            "tor-open",
            (
                "New Tor window",
                Some(t("A private window whose traffic goes through Tor. It opens when Tor is ready to carry it.").into()),
            ),
            "Open",
            set(cx, "tor-open", "open"),
        ));
        rows.extend(status(&view.status, look, cx));
        rows.extend(check(&view, look, cx));
        rows.extend(program(&view, look, cx));
    }
    let signed = phrase(
        "Tor Browser Developers, {}",
        &[&fingerprint_groups(release::SIGNING_FINGERPRINT)],
    );
    let source = vec![
        row(
            tk,
            medium,
            t("Download from"),
            Some(release::BASE_URL.into()),
            Vec::new(),
        ),
        row(tk, medium, t("Signed by"), Some(signed.into()), Vec::new()),
    ];
    vec![
        group(
            tk,
            t("Tor window"),
            t("A Tor window is a private window whose traffic goes through Tor, so the sites you visit see Tor's address and not yours. It is not Tor Browser. It does not hide what your browser tells every site about itself (its version, screen, fonts, language and settings), so a site can tell that it is Sid and may recognize it again. Do not use it to sign in to accounts that know who you are."),
            card(tk, rows),
        )
        .into_any_element(),
        group(
            tk,
            t("What a Tor window does"),
            "",
            card(tk, said(look, &[
                ("Goes through Tor", "All of the window's page traffic goes out through Tor. Tor looks up the names of sites, not this computer. While Tor is not ready the window has no way out at all."),
                ("Cannot leak around Tor", "WebRTC is limited to what goes through Tor, QUIC and other UDP are not used, and the window looks nothing up ahead of time."),
                ("Keeps nothing", "No history, saved passwords, cards or addresses, no extensions and no third-party cookies. Cookies and site data go when the last Tor window closes."),
                ("Opens onion addresses", "Addresses that end in .onion open, since Tor handles them."),
                ("Does not hide that it is Sid", "Sites can see which browser it is, the size of the screen, the fonts and the language. People who use Tor Browser look alike to sites; people who use this window do not."),
            ])),
        )
        .into_any_element(),
        group(
            tk,
            t("How to tell that Tor works"),
            "",
            card(tk, said(look, &[
                ("Connecting", "Tor first reaches a relay, downloads the signed list of the network's relays, reads what they offer, and builds an encrypted path through three of them. The bar of a Tor window fills as it goes, and nothing the window loads leaves this computer before it is done."),
                ("Checked by Sid", "As soon as Tor is connected, Sid asks the Tor Project's check.torproject.org, through Tor, whether the request came from the Tor network. The answer, with the address sites see, shows in the bar and on the Tor window's start page."),
                ("See it yourself", "In a Tor window, press Test in a page: check.torproject.org should say that the browser is configured to use Tor. The same page in a regular window says that you are not using Tor, and shows your own address."),
            ])),
        )
        .into_any_element(),
        group(
            tk,
            t("Where Tor comes from"),
            t("Tor is the program on this computer, or the official Tor Expert Bundle that Sid downloaded after you agreed. Nothing is installed that was not signed by the Tor Project."),
            card(tk, source),
        )
        .into_any_element(),
    ]
}

/// The signing key's fingerprint, four characters at a time.
fn fingerprint_groups(fingerprint: &str) -> String {
    fingerprint
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// How Tor is: starting, connecting with its bar in Tor's purple, connected, or failed.
fn status(status: &Status, look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let tor = t("Tor");
    Some(match status {
        Status::Off => return None,
        Status::Starting => row(tk, medium, tor, Some(t("Starting Tor…").into()), Vec::new()),
        Status::Connecting { percent, .. } => {
            let step = stage::step(*percent);
            let said = phrase(
                "Connecting to Tor… {}% · Step {} of 4: {}",
                &[percent, &(step + 1), &t(stage::STEPS[step])],
            );
            let words = row(tk, medium, tor, Some(said.into()), Vec::new());
            let bar = Progress::new(
                plain(tk),
                f32::from(*percent) / 100.,
                rgb(crate::window::tor::ACCENT),
            );
            div()
                .flex()
                .flex_col()
                .child(words)
                .child(
                    div()
                        .px(design_tokens::row::PAD_X)
                        .pb(design_tokens::row::PAD_Y)
                        .child(bar),
                )
                .into_any_element()
        }
        Status::Ready => row(
            tk,
            medium,
            tor,
            Some(t("Connected. Tor window traffic goes through Tor.").into()),
            Vec::new(),
        ),
        Status::Failed(why) => row(
            tk,
            medium,
            t("Tor could not start"),
            Some(SharedString::from(why.clone())),
            vec![
                button(
                    tk,
                    medium,
                    "tor-retry",
                    t("Try again"),
                    set(cx, "tor-retry", "retry"),
                )
                .into_any_element(),
            ],
        ),
    })
}

/// What the Tor Project's check said, with the way to check again once Tor is connected.
fn check(view: &View, look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let (said, _) = crate::window::tor::check_line(&view.check)?;
    let again = matches!(view.status, Status::Ready) && !matches!(view.check, Check::Checking);
    let controls = if again {
        vec![
            button(
                look.tk,
                look.medium,
                "tor-check",
                t("Check again"),
                set(cx, "tor-check", "check"),
            )
            .into_any_element(),
        ]
    } else {
        Vec::new()
    };
    Some(row(
        look.tk,
        look.medium,
        t("Checked through Tor"),
        Some(said.into()),
        controls,
    ))
}

/// The Tor program on this computer, and installing it when there is none.
fn program(view: &View, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let title = t("Tor on this computer");
    let working = matches!(view.install, Install::Working(_));
    let mut rows = Vec::new();
    match &view.found {
        Some((_, version)) if view.built_in => rows.push(row(
            tk,
            medium,
            title,
            Some(phrase("Built into Sid: Tor {}", &[version]).into()),
            Vec::new(),
        )),
        Some((path, version)) => rows.push(row(
            tk,
            medium,
            title,
            Some(phrase("Tor {} at {}", &[version, path]).into()),
            Vec::new(),
        )),
        None if view.supported && !working => rows.push(row(
            tk,
            medium,
            title,
            Some(t("Sid found no Tor. It can download the official Tor Expert Bundle (about 20 MB) and check that the Tor Project signed it.").into()),
            vec![button(tk, medium, "tor-install", t("Download Tor"), open_sheet(cx, INSTALL)).into_any_element()],
        )),
        None if view.supported => {}
        None => rows.push(row(
            tk,
            medium,
            title,
            Some(t("Sid found no Tor, and the Tor Project makes no bundle for this computer. Install Tor yourself and open this page again.").into()),
            Vec::new(),
        )),
    }
    let installing = match &view.install {
        Install::Idle => None,
        Install::Working(note) => Some((t("Installing Tor"), SharedString::from(*note))),
        Install::Failed(why) => Some((t("Tor was not installed"), SharedString::from(why.clone()))),
        Install::Done(version) => Some((
            t("Tor was installed"),
            phrase("Version {}", &[version]).into(),
        )),
    };
    if let Some((title, said)) = installing {
        rows.push(row(tk, medium, title, Some(said), Vec::new()));
    }
    rows
}

/// The question before the Tor Expert Bundle is downloaded, when it is the sheet open.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    (open.as_ref() == INSTALL).then(|| {
        confirm_sheet(
            look,
            cx,
            ("tor-install", "install"),
            (
                "Download Tor",
                "Download the Tor Expert Bundle? This computer connects to dist.torproject.org and keys.openpgp.org directly for it, not through Tor and not through a proxy. Sid checks that the list of hashes is signed by the Tor Browser Developers key before it installs anything, and installs it in its own folder.",
            ),
        )
    })
}

/// Reset Settings: the profile's settings back to their defaults, behind a question.
pub(super) fn reset(look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    vec![
        card(
            look.tk,
            vec![button_row(
                look,
                "reset",
                (
                    "Restore settings to their original defaults",
                    Some(t("Restore appearance, search, startup, downloads and site permissions. Bookmarks and history are kept.").into()),
                ),
                "Reset settings",
                open_sheet(cx, RESET),
            )],
        )
        .into_any_element(),
    ]
}

/// The question before the profile's settings go back to their defaults, when it is open.
pub(super) fn reset_sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    let question = if cfg!(target_os = "macos") {
        "Restore the browser preferences for this profile and turn off Stealth mode for all Sid windows?"
    } else {
        "Restore the browser preferences for this profile?"
    };
    (open.as_ref() == RESET)
        .then(|| confirm_sheet(look, cx, ("reset", "confirm"), ("Reset settings", question)))
}
