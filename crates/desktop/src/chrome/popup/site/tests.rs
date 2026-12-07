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
