//! What an extension may do on the site in front, as Chrome's extensions menu sorts them: those
//! that can read and change it, those that asked and wait for a click, and those that do not need
//! it. Read from what the profile's preferences say (`engine_cef::Extension`): the sites the
//! extension asks for, whether its access waits for a click, and the sites let in since.

use engine_cef::Extension;

/// Where an extension stands on the site in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SiteAccess {
    /// It can see and change the site.
    Full,
    /// It asks for the site and waits for a click there.
    Requested,
    /// It does not need the site.
    NotNeeded,
}

/// `extension`'s access to `host`, the site in front (none for a page that is not a web page,
/// where no extension runs).
pub(crate) fn site_access(extension: &Extension, host: Option<&str>) -> SiteAccess {
    let Some(host) = host.filter(|host| !host.is_empty()) else {
        return SiteAccess::NotNeeded;
    };
    let wants = extension.all_sites || extension.sites.iter().any(|site| reaches(site, host));
    if !wants {
        return SiteAccess::NotNeeded;
    }
    let let_in = !extension.withheld
        || extension
            .granted_sites
            .iter()
            .any(|site| site == "*" || reaches(site, host));
    if let_in {
        SiteAccess::Full
    } else {
        SiteAccess::Requested
    }
}

/// Whether a site of a pattern (`example.org`, `*.example.org`, `*`) reaches `host`.
fn reaches(site: &str, host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let site = site.to_ascii_lowercase();
    if site == "*" {
        return true;
    }
    match site.strip_prefix("*.") {
        Some(domain) => host == domain || host.ends_with(&format!(".{domain}")),
        None => host == site,
    }
}

/// The host of the page at `address`, for a web page.
pub(crate) fn host_of(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https")
        .then(|| url.host_str().map(str::to_owned))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extension(all: bool, sites: &[&str], withheld: bool, granted: &[&str]) -> Extension {
        Extension {
            all_sites: all,
            sites: sites.iter().map(|site| (*site).to_owned()).collect(),
            withheld,
            granted_sites: granted.iter().map(|site| (*site).to_owned()).collect(),
            ..Extension::default()
        }
    }

    #[test]
    fn an_extension_that_reads_every_site_has_full_access_unless_it_waits_for_a_click() {
        let everywhere = extension(true, &[], false, &[]);
        assert_eq!(
            site_access(&everywhere, Some("news.example")),
            SiteAccess::Full
        );
        let on_click = extension(true, &[], true, &[]);
        assert_eq!(
            site_access(&on_click, Some("news.example")),
            SiteAccess::Requested
        );
        // Let in on this site since.
        let let_in = extension(true, &[], true, &["*.example"]);
        assert_eq!(site_access(&let_in, Some("news.example")), SiteAccess::Full);
        assert_eq!(
            site_access(&let_in, Some("other.org")),
            SiteAccess::Requested
        );
    }

    #[test]
    fn an_extension_for_some_sites_needs_nothing_elsewhere() {
        let mail = extension(false, &["*.mail.example", "docs.example"], false, &[]);
        assert_eq!(
            site_access(&mail, Some("inbox.mail.example")),
            SiteAccess::Full
        );
        assert_eq!(site_access(&mail, Some("mail.example")), SiteAccess::Full);
        assert_eq!(site_access(&mail, Some("docs.example")), SiteAccess::Full);
        assert_eq!(
            site_access(&mail, Some("x.docs.example")),
            SiteAccess::NotNeeded
        );
        assert_eq!(
            site_access(&mail, Some("evilmail.example")),
            SiteAccess::NotNeeded
        );
        let none = extension(false, &[], false, &[]);
        assert_eq!(
            site_access(&none, Some("news.example")),
            SiteAccess::NotNeeded
        );
    }

    #[test]
    fn no_extension_runs_on_a_page_that_is_not_a_web_page() {
        let everywhere = extension(true, &[], false, &[]);
        assert_eq!(site_access(&everywhere, None), SiteAccess::NotNeeded);
        assert_eq!(
            host_of("https://Docs.Example/a?b"),
            Some("docs.example".into())
        );
        assert_eq!(host_of("sid://settings"), None);
        assert_eq!(host_of("chrome://extensions/"), None);
    }
}
