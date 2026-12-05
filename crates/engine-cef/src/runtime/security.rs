//! What the site panel says about a page's connection: the certificate its server presented
//! and how the page was fetched.

use browser_core::TabId;
use cef::{
    CefString, CefStringUserfree, ImplBrowserHost as _, ImplNavigationEntry as _,
    ImplSslstatus as _, ImplX509CertPrincipal as _, ImplX509Certificate as _, SslVersion,
    X509CertPrincipal,
};

use super::Engine;

/// A page's encrypted connection and the certificate its server presented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCertificate {
    /// Who the certificate was issued to.
    pub subject: String,
    /// Who issued it.
    pub issuer: String,
    /// Seconds since the Unix epoch.
    pub valid_from: i64,
    pub valid_until: i64,
    /// The protocol, such as "TLS 1.3".
    pub protocol: &'static str,
    pub mixed: MixedContent,
}

/// Content the page fetched without encryption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedContent {
    None,
    /// Images or media came over plain HTTP.
    Shown,
    /// Scripts or other active content came over plain HTTP.
    Ran,
}

impl Engine {
    /// The certificate of a tab's current page, when it was fetched over a secure connection.
    /// Loads with certificate errors never commit (Sid does not offer to proceed), so a page
    /// that has one passed Chromium's checks.
    pub fn certificate(&self, id: TabId) -> Option<PageCertificate> {
        let entry = self
            .pages
            .get(&id)?
            .host()?
            .visible_navigation_entry()?;
        let status = entry.sslstatus()?;
        if status.is_secure_connection() == 0 {
            return None;
        }
        let certificate = status.x509_certificate()?;
        Some(PageCertificate {
            subject: principal(certificate.subject()),
            issuer: principal(certificate.issuer()),
            valid_from: unix_seconds(certificate.valid_start().val),
            valid_until: unix_seconds(certificate.valid_expiry().val),
            protocol: protocol(status.sslversion()),
            mixed: mixed_content(content_flags(&status)),
        })
    }
}

/// The content-status flags, read as the bit mask Chromium returns. The binding's enum cannot
/// hold both flags at once, so the function is called through a pointer that returns the
/// plain integer the C enum is.
fn content_flags(status: &cef::Sslstatus) -> u32 {
    let raw = status.get_raw();
    if raw.is_null() {
        return 0;
    }
    // SAFETY: `raw` is the live status object `status` holds a reference to.
    let Some(get) = (unsafe { (*raw).get_content_status }) else {
        return 0;
    };
    type Flags = unsafe extern "C" fn(*mut cef::sys::_cef_sslstatus_t) -> u32;
    // SAFETY: the C function returns `cef_ssl_content_status_t`, a 32-bit unsigned enum
    // (`#[repr(u32)]` in the binding), so reading it as `u32` has the same ABI and accepts
    // every combination of its flags.
    let get: Flags = unsafe { std::mem::transmute(get) };
    // SAFETY: called on the UI thread with the object it belongs to.
    unsafe { get(raw) }
}

fn mixed_content(flags: u32) -> MixedContent {
    const DISPLAYED: u32 = 1;
    const RAN: u32 = 2;
    if flags & RAN != 0 {
        MixedContent::Ran
    } else if flags & DISPLAYED != 0 {
        MixedContent::Shown
    } else {
        MixedContent::None
    }
}

fn protocol(version: SslVersion) -> &'static str {
    match version.as_ref() {
        cef::sys::cef_ssl_version_t::SSL_CONNECTION_VERSION_TLS1_3 => "TLS 1.3",
        cef::sys::cef_ssl_version_t::SSL_CONNECTION_VERSION_TLS1_2 => "TLS 1.2",
        cef::sys::cef_ssl_version_t::SSL_CONNECTION_VERSION_TLS1_1 => "TLS 1.1",
        cef::sys::cef_ssl_version_t::SSL_CONNECTION_VERSION_TLS1 => "TLS 1.0",
        cef::sys::cef_ssl_version_t::SSL_CONNECTION_VERSION_QUIC => "QUIC",
        _ => "TLS",
    }
}

/// A certificate's subject or issuer: its common name, with the organization when it names
/// a different one.
fn principal(principal: Option<X509CertPrincipal>) -> String {
    let Some(principal) = principal else {
        return String::new();
    };
    let common = text(principal.common_name());
    let mut names = cef::CefStringList::new();
    principal.organization_names(Some(&mut names));
    let organization = names.into_iter().next().unwrap_or_default();
    let shown = if common.is_empty() {
        text(principal.display_name())
    } else {
        common
    };
    describe(shown, organization)
}

fn describe(name: String, organization: String) -> String {
    if organization.is_empty() || organization == name {
        name
    } else if name.is_empty() {
        organization
    } else {
        format!("{name} ({organization})")
    }
}

fn text(value: CefStringUserfree) -> String {
    CefString::from(&value).to_string()
}

/// Chromium's times count microseconds from 1601-01-01 UTC.
fn unix_seconds(microseconds: i64) -> i64 {
    const UNIX_EPOCH_FROM_1601: i64 = 11_644_473_600;
    microseconds.div_euclid(1_000_000) - UNIX_EPOCH_FROM_1601
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromium_times_become_unix_seconds() {
        // 2024-01-01T00:00:00Z.
        assert_eq!(unix_seconds(13_348_540_800_000_000), 1_704_067_200);
        assert_eq!(unix_seconds(11_644_473_600_000_000), 0);
    }

    #[test]
    fn mixed_content_takes_the_worse_flag() {
        assert_eq!(mixed_content(0), MixedContent::None);
        assert_eq!(mixed_content(1), MixedContent::Shown);
        assert_eq!(mixed_content(2), MixedContent::Ran);
        assert_eq!(mixed_content(3), MixedContent::Ran);
    }

    #[test]
    fn names_show_the_organization_once() {
        assert_eq!(
            describe("example.com".into(), "Example Inc.".into()),
            "example.com (Example Inc.)"
        );
        assert_eq!(describe("R11".into(), String::new()), "R11");
        assert_eq!(describe(String::new(), "Let's Encrypt".into()), "Let's Encrypt");
        assert_eq!(describe("Same".into(), "Same".into()), "Same");
    }
}
