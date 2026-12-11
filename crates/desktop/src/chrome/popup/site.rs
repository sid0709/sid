//! The panel of a site, which the button beside the address opens. It is laid out as Chrome's page
//! information is: the name of the site, whether its connection is secure, the permissions that
//! were allowed or blocked for it, its cookies, and the way to the settings of the site. The
//! connection and the cookies each have a page of their own, which the panel goes to and comes
//! back from.

mod parts;
#[cfg(test)]
mod tests;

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
use parts::{chevron, entry, header, link, page_title, shell};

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
