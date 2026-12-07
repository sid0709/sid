//! The panel of a site, which the button beside the address opens. It is laid out as Chrome's page
//! information is: the name of the site, whether its connection is secure, the permissions that
//! were allowed or blocked for it, its cookies, and the way to the settings of the site. The
//! connection and the cookies each have a page of their own, which the panel goes to and comes
//! back from.

use browser_core::{NEW_TAB, SitePermission, SiteRule, site_origin};
use engine_cef::{MixedContent, PageCertificate};
use gpui::{Context, Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    controls::{Tones, switch},
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    toolbar::round_button,
    window::BrowserWindow,
};

use super::{detail, separator};

/// The page of the panel that is shown: the panel itself, or one of the pages it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SitePage {
    #[default]
    Main,
    Connection,
    Cookies,
}

/// How far the page that is shown can be trusted with what a person sends it, as the first row of
/// the panel says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Secure,
    /// Encrypted, but images or media of the page came without encryption.
    PartlySecure,
    /// Encrypted, but scripts of the page came without encryption.
    NotFullySecure,
    NotSecure,
    /// One of Sid's own pages, which was never on the network.
    Sid,
    /// Something that is not on the web: a file, for one.
    Local,
}

impl Standing {
    fn of(address: &str, certificate: Option<&PageCertificate>) -> Self {
        if address == NEW_TAB || address.starts_with("sid://") {
            Self::Sid
        } else if address.starts_with("https://") {
            match certificate.map(|certificate| certificate.mixed) {
                Some(MixedContent::Shown) => Self::PartlySecure,
                Some(MixedContent::Ran) => Self::NotFullySecure,
                Some(MixedContent::None) | None => Self::Secure,
            }
        } else if address.starts_with("http://") {
            Self::NotSecure
        } else {
            Self::Local
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Secure => "Connection is secure",
            Self::PartlySecure => "Connection is partly secure",
            Self::NotFullySecure => "Connection is not fully secure",
            Self::NotSecure => "Connection is not secure",
            Self::Sid => "This is a Sid page",
            Self::Local => "This page is not on the web",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Secure | Self::PartlySecure => "lock-fill",
            Self::NotFullySecure | Self::NotSecure => "warning",
            Self::Sid | Self::Local => "info",
        }
    }

    fn tint(self, palette: Palette) -> u32 {
        match self {
            Self::NotFullySecure | Self::NotSecure => palette.amber,
            _ => palette.muted,
        }
    }
}

/// What the panel says about the page that is shown.
struct Site {
    /// What the panel is titled with: the host of the page.
    title: String,
    standing: Standing,
    certificate: Option<PageCertificate>,
    /// What the site's permissions and cookies are kept under. Only a page of the web has one.
    origin: Option<String>,
}

impl Site {
    fn of(browser: &BrowserWindow) -> Option<Self> {
        let tab = browser.tabs.active()?;
        let address = tab.address.as_str();
        let certificate = address
            .starts_with("https://")
            .then(|| browser.engine.certificate(tab.id))
            .flatten();
        let web = address.starts_with("http://") || address.starts_with("https://");
        let title = if address == NEW_TAB {
            t("Sid Start Page").to_owned()
        } else {
            url::Url::parse(address)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_else(|| t("Site Information").to_owned())
        };
        Some(Self {
            title,
            standing: Standing::of(address, certificate.as_ref()),
            origin: web.then(|| site_origin(address)).flatten(),
            certificate,
        })
    }
}

pub(super) fn panel(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let Some(site) = Site::of(browser) else {
        return shell(palette).child(header(t("Site Information"), false, palette, cx));
    };
    match (browser.site_page, &site.origin) {
        (SitePage::Connection, _) => connection_page(&site, palette, cx),
        (SitePage::Cookies, Some(origin)) => cookies_page(&site, origin, browser, palette, cx),
        _ => main_page(&site, browser, palette, cx),
    }
}

/// The panel itself: the connection, the permissions that were set, the cookies and the settings
/// of the site, each a row.
fn main_page(
    site: &Site,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let standing = site.standing;
    let connection = entry(
        "site-connection",
        standing.glyph(),
        t(standing.title()),
        standing.tint(palette),
        palette,
    );
    let page = shell(palette).child(header(site.title.clone(), false, palette, cx));
    let Some(origin) = site.origin.clone() else {
        // A page that is not on the web has no connection to look into, and no site to set.
        return page.child(connection);
    };
    let mut page = page.child(
        link(connection, palette)
            .child(chevron(palette))
            .on_click(cx.listener(|view, _, _, cx| view.show_site_page(SitePage::Connection, cx))),
    );
    let set = permissions_set(browser.profile.site_preferences.rules.get(&origin));
    if !set.is_empty() {
        let tones = Tones::of(palette);
        page = page.child(separator(palette));
        for (index, (kind, allowed)) in set.into_iter().enumerate() {
            let origin = origin.clone();
            page = page.child(
                entry(
                    ("site-permission", index),
                    permission_glyph(kind),
                    t(permission_name(kind)),
                    palette.muted,
                    palette,
                )
                .child(
                    switch(("site-permission-switch", index), allowed, true, tones).on_click(
                        cx.listener(move |view, _, _, cx| {
                            view.set_site_permission(&origin, kind, Some(!allowed), cx)
                        }),
                    ),
                ),
            );
        }
        let reset = origin.clone();
        page = page.child(
            link(
                entry(
                    "site-reset-permissions",
                    "reload",
                    t("Reset permissions"),
                    palette.muted,
                    palette,
                ),
                palette,
            )
            .on_click(cx.listener(move |view, _, _, cx| view.reset_site_permissions(&reset, cx))),
        );
    }
    page.child(separator(palette))
        .child(
            link(
                entry(
                    "site-cookies",
                    "cookie",
                    t("Cookies and site data"),
                    palette.muted,
                    palette,
                ),
                palette,
            )
            .child(chevron(palette))
            .on_click(cx.listener(|view, _, _, cx| view.show_site_page(SitePage::Cookies, cx))),
        )
        .child(
            link(
                entry(
                    "site-settings",
                    "sliders",
                    t("Site settings"),
                    palette.muted,
                    palette,
                ),
                palette,
            )
            .child(icon("external", 12., palette.subtle))
            .on_click(
                cx.listener(move |view, _, window, cx| {
                    view.open_site_settings(&origin, window, cx)
                }),
            ),
        )
}

/// What is known of the connection: how it stands, and the certificate the site showed.
fn connection_page(site: &Site, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let standing = site.standing;
    shell(palette)
        .child(header(site.title.clone(), true, palette, cx))
        .child(page_title(
            standing.glyph(),
            t(standing.title()),
            standing.tint(palette),
        ))
        .children(
            connection_lines(standing, site.certificate.as_ref(), now_seconds())
                .into_iter()
                .map(|line| detail(line, palette)),
        )
}

/// The site's third-party cookies, which a person who blocks them can let through for the site.
fn cookies_page(
    site: &Site,
    origin: &str,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let blocks = browser.profile.preferences.web.block_third_party_cookies;
    let allowed = browser
        .profile
        .site_preferences
        .cookie_exceptions
        .contains(origin);
    let origin = origin.to_owned();
    shell(palette)
        .child(header(site.title.clone(), true, palette, cx))
        .child(page_title(
            "cookie",
            t("Cookies and site data"),
            palette.muted,
        ))
        .child(detail(t(cookies_note(blocks, allowed)), palette))
        .when(blocks, |page| {
            page.child(
                entry(
                    "site-third-party-cookies",
                    "globe",
                    t("Third-party cookies"),
                    palette.muted,
                    palette,
                )
                .child(
                    switch(
                        "site-third-party-cookies-switch",
                        allowed,
                        true,
                        Tones::of(palette),
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.toggle_cookie_exception(origin.clone(), cx)
                    })),
                ),
            )
        })
}

/// The panel's lines for the connection, under its title: what it means for what a person sends,
/// and what the certificate says.
fn connection_lines(
    standing: Standing,
    certificate: Option<&PageCertificate>,
    now: i64,
) -> Vec<String> {
    let mut lines = Vec::new();
    match standing {
        Standing::Secure => lines.push(
            t("Information you send to this site, such as passwords or card numbers, is private.")
                .to_owned(),
        ),
        Standing::NotSecure => {
            lines.push(t("Not secure: loaded without encryption (HTTP)").to_owned());
            lines.push(
                t("Don’t enter anything private on this site, because others on the network could read it.")
                    .to_owned(),
            );
        }
        Standing::PartlySecure | Standing::NotFullySecure | Standing::Sid | Standing::Local => {}
    }
    if let Some(certificate) = certificate {
        lines.push(connection(certificate));
        lines.extend(certificate_lines(certificate, now));
    }
    lines
}

/// How the page was fetched, from the protocol and the content that came without encryption.
fn connection(certificate: &PageCertificate) -> String {
    match certificate.mixed {
        MixedContent::None => phrase("Secure connection ({})", &[&certificate.protocol]),
        MixedContent::Shown => {
            t("Partly secure: images or media came without encryption").to_owned()
        }
        MixedContent::Ran => t("Not fully secure: scripts came without encryption").to_owned(),
    }
}

/// The certificate's lines in the panel: who it names, who issued it, when it is valid.
fn certificate_lines(certificate: &PageCertificate, now: i64) -> Vec<String> {
    let mut lines = Vec::new();
    if !certificate.subject.is_empty() {
        lines.push(phrase("Certificate issued to {}", &[&certificate.subject]));
    }
    if !certificate.issuer.is_empty() {
        lines.push(phrase("Issued by {}", &[&certificate.issuer]));
    }
    let until = day(certificate.valid_until);
    lines.push(if now > certificate.valid_until {
        phrase("Expired on {}", &[&until])
    } else if now < certificate.valid_from {
        phrase("Not valid until {}", &[&day(certificate.valid_from)])
    } else {
        phrase(
            "Valid from {} to {}",
            &[&day(certificate.valid_from), &until],
        )
    });
    lines
}

fn cookies_note(blocks_third_party: bool, allowed_here: bool) -> &'static str {
    if !blocks_third_party {
        "Third-party cookies are allowed."
    } else if allowed_here {
        "Third-party cookies are allowed on this site."
    } else {
        "Third-party cookies are blocked on this site."
    }
}

/// The permissions that a person has allowed or blocked for a site, in the order Settings lists
/// them, each with whether it is allowed. The ones that are still asked for are not in it.
fn permissions_set(rule: Option<&SiteRule>) -> Vec<(SitePermission, bool)> {
    let Some(rule) = rule else {
        return Vec::new();
    };
    SitePermission::ALL
        .iter()
        .filter_map(|(kind, ..)| rule.permissions.get(kind).map(|allowed| (*kind, *allowed)))
        .collect()
}

fn permission_name(kind: SitePermission) -> &'static str {
    SitePermission::ALL
        .iter()
        .find(|(known, ..)| *known == kind)
        .map_or("", |(_, _, name)| *name)
}

fn permission_glyph(kind: SitePermission) -> &'static str {
    match kind {
        SitePermission::Camera => "camera",
        SitePermission::Microphone => "mic",
        SitePermission::Location => "location",
        SitePermission::Notifications => "bell",
        SitePermission::Clipboard => "copy",
        SitePermission::AutomaticDownloads => "download-circle",
        SitePermission::ThirdPartyStorage => "cookie",
        SitePermission::Sound => "waveform",
        _ => "sliders",
    }
}

fn day(seconds: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(seconds).map_or_else(
        |_| t("an unknown date").to_owned(),
        |moment| {
            format!(
                "{:04}-{:02}-{:02}",
                moment.year(),
                u8::from(moment.month()),
                moment.day()
            )
        },
    )
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

fn shell(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(6.))
        .text_color(rgb(palette.ink))
}

/// The top of a page of the panel: the site's name, with a way back on the pages the panel opens.
/// The panel draws its own button to close it over the right end.
fn header(
    title: impl Into<SharedString>,
    back: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .h(px(36.))
        .flex()
        .items_center()
        .gap(px(4.))
        .pl(px(if back { 4. } else { 10. }))
        .pr(px(34.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(back, |header| {
            header.child(
                round_button("site-back", 26., palette, true)
                    .child(icon("back", 12., palette.muted))
                    .on_click(
                        cx.listener(|view, _, _, cx| view.show_site_page(SitePage::Main, cx)),
                    ),
            )
        })
        .child(div().min_w_0().truncate().child(title.into()))
}

/// What a page of the panel other than the first is about, over its lines.
fn page_title(glyph: &'static str, title: &'static str, tint: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .py(px(6.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(glyph, 16., tint).flex_none())
        .child(div().min_w_0().child(title))
}

/// A row of the panel: a mark, a label, and what goes at the end (a chevron, or a switch).
fn entry(
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    tint: u32,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(38.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .rounded(px(10.))
        .text_size(px(13.))
        .text_color(rgb(palette.ink))
        .child(icon(glyph, 16., tint).flex_none())
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

/// A row that does something when it is pressed.
fn link(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}

fn chevron(palette: Palette) -> impl IntoElement {
    icon("next", 10., palette.subtle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(mixed: MixedContent) -> PageCertificate {
        PageCertificate {
            subject: "example.com (Example Inc.)".into(),
            issuer: "R11 (Let's Encrypt)".into(),
            // 2026-01-01 and 2026-04-01.
            valid_from: 1_767_225_600,
            valid_until: 1_775_001_600,
            protocol: "TLS 1.3",
            mixed,
        }
    }

    #[test]
    fn the_panel_names_the_certificate_and_its_dates() {
        let lines = certificate_lines(&certificate(MixedContent::None), 1_770_000_000);
        assert_eq!(
            lines,
            [
                "Certificate issued to example.com (Example Inc.)",
                "Issued by R11 (Let's Encrypt)",
                "Valid from 2026-01-01 to 2026-04-01",
            ]
        );
        let expired = certificate_lines(&certificate(MixedContent::None), 1_780_000_000);
        assert_eq!(expired[2], "Expired on 2026-04-01");
        let early = certificate_lines(&certificate(MixedContent::None), 1_760_000_000);
        assert_eq!(early[2], "Not valid until 2026-01-01");
    }

    #[test]
    fn unencrypted_content_is_named_in_the_first_line() {
        assert_eq!(
            connection(&certificate(MixedContent::None)),
            "Secure connection (TLS 1.3)"
        );
        assert!(connection(&certificate(MixedContent::Ran)).starts_with("Not fully secure"));
        assert!(connection(&certificate(MixedContent::Shown)).starts_with("Partly secure"));
    }

    #[test]
    fn the_connection_stands_as_the_address_and_the_certificate_say() {
        let of = |address, mixed: Option<MixedContent>| {
            Standing::of(address, mixed.map(certificate).as_ref())
        };
        assert_eq!(of("https://example.com/", None), Standing::Secure);
        assert_eq!(
            of("https://example.com/", Some(MixedContent::None)),
            Standing::Secure
        );
        assert_eq!(
            of("https://example.com/", Some(MixedContent::Shown)),
            Standing::PartlySecure
        );
        assert_eq!(
            of("https://example.com/", Some(MixedContent::Ran)),
            Standing::NotFullySecure
        );
        assert_eq!(of("http://example.com/", None), Standing::NotSecure);
        assert_eq!(of("sid://settings/privacy", None), Standing::Sid);
        assert_eq!(of(NEW_TAB, None), Standing::Sid);
        assert_eq!(of("file:///tmp/page.html", None), Standing::Local);
        // A page with no encryption is not made safe by a certificate that is left over.
        assert_eq!(
            of("http://example.com/", Some(MixedContent::None)),
            Standing::NotSecure
        );
    }

    #[test]
    fn a_page_that_is_not_secure_says_what_to_do_about_it() {
        let lines = connection_lines(Standing::NotSecure, None, 0);
        assert!(lines[0].starts_with("Not secure"));
        assert!(lines[1].contains("private"));
        let secure = connection_lines(
            Standing::Secure,
            Some(&certificate(MixedContent::None)),
            1_770_000_000,
        );
        assert_eq!(secure.len(), 5);
        assert!(secure[0].contains("private"));
        assert_eq!(secure[1], "Secure connection (TLS 1.3)");
        // Sid's own pages have no certificate and nothing to say about a connection.
        assert!(connection_lines(Standing::Sid, None, 0).is_empty());
    }

    #[test]
    fn only_the_permissions_that_were_set_are_listed_in_the_order_of_settings() {
        assert!(permissions_set(None).is_empty());
        assert!(permissions_set(Some(&SiteRule::default())).is_empty());
        let mut rule = SiteRule::default();
        rule.permissions
            .insert(SitePermission::Notifications, false);
        rule.permissions.insert(SitePermission::Camera, true);
        rule.permissions.insert(SitePermission::Location, true);
        assert_eq!(
            permissions_set(Some(&rule)),
            [
                (SitePermission::Location, true),
                (SitePermission::Camera, true),
                (SitePermission::Notifications, false),
            ]
        );
    }

    #[test]
    fn every_permission_has_a_name_and_a_mark() {
        for (kind, _, name) in SitePermission::ALL {
            assert_eq!(permission_name(kind), name);
            assert!(!permission_glyph(kind).is_empty());
        }
    }

    #[test]
    fn the_cookies_page_says_what_the_site_gets() {
        assert_eq!(
            cookies_note(false, false),
            "Third-party cookies are allowed."
        );
        assert_eq!(
            cookies_note(true, true),
            "Third-party cookies are allowed on this site."
        );
        assert_eq!(
            cookies_note(true, false),
            "Third-party cookies are blocked on this site."
        );
    }
}
