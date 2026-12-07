//! Tests of the threat lists.

use super::*;

#[test]
fn web_risk_uses_the_canonical_public_expressions() {
    let expressions = threat_expressions("https://WWW.Example.ORG./a%252F../b?#ignored");
    assert_eq!(
        expressions,
        [
            "www.example.org/b?",
            "www.example.org/b",
            "www.example.org/",
            "example.org/b?",
            "example.org/b",
            "example.org/",
        ]
    );
    assert!(threat_expressions("http://192.168.0.5/secret").is_empty());
    assert!(threat_expressions("https://portal.internal/secret").is_empty());
}

/// The expressions of an address, as text.
fn looked_up(address: &str) -> Vec<String> {
    expressions(&parts(address).unwrap())
}

fn built(phishing: &str, malware: &str) -> ThreatList {
    ThreatList::from_feeds([(phishing, Threat::Phishing), (malware, Threat::Malware)])
}

#[test]
fn an_address_is_looked_up_under_its_hosts_and_paths() {
    // The examples of Google's Safe Browsing documentation.
    assert_eq!(
        looked_up("http://a.b.c/1/2.html?param=1"),
        [
            "a.b.c/1/2.html?param=1",
            "a.b.c/1/2.html",
            "a.b.c/",
            "a.b.c/1/",
            "b.c/1/2.html?param=1",
            "b.c/1/2.html",
            "b.c/",
            "b.c/1/",
        ]
    );
    // Only the last five components count, and the top-level domain alone is no site.
    assert_eq!(
        looked_up("http://a.b.c.d.e.f.g/1.html"),
        [
            "a.b.c.d.e.f.g/1.html",
            "a.b.c.d.e.f.g/",
            "c.d.e.f.g/1.html",
            "c.d.e.f.g/",
            "d.e.f.g/1.html",
            "d.e.f.g/",
            "e.f.g/1.html",
            "e.f.g/",
            "f.g/1.html",
            "f.g/",
        ]
    );
    // An IP address has no suffixes.
    assert_eq!(looked_up("http://1.2.3.4/1/"), ["1.2.3.4/1/", "1.2.3.4/"]);
    // Three folders down at most.
    assert_eq!(
        looked_up("http://x.org/1/2/3/4/5/6.html"),
        [
            "x.org/1/2/3/4/5/6.html",
            "x.org/",
            "x.org/1/",
            "x.org/1/2/",
            "x.org/1/2/3/",
        ]
    );
}

#[test]
fn addresses_are_made_canonical_before_they_are_looked_up() {
    let canonical = |address: &str| {
        let parts = parts(address).unwrap();
        entry_expression(&parts)
    };
    for (address, expected) in [
        ("http://host/%25%32%35", "host/%25"),
        ("http://host/%25%32%35%25%32%35", "host/%25%25"),
        ("http://host/%2525252525252525", "host/%25"),
        ("http://host/asdf%25%32%35asd", "host/asdf%25asd"),
        ("http://host/%%%25%32%35asd%%", "host/%25%25%25asd%25%25"),
        ("http://www.google.com/", "www.google.com/"),
        (
            "http://%31%36%38%2e%31%38%38%2e%39%39%2e%32%36/%2E%73%65%63%75%72%65/%77%77%77%2E%65%62%61%79%2E%63%6F%6D/",
            "168.188.99.26/.secure/www.ebay.com/",
        ),
        ("http://3279880203/blah", "195.127.0.11/blah"),
        ("http://www.google.com/blah/..", "www.google.com/"),
        ("http://www.evil.com/blah#frag", "www.evil.com/blah"),
        ("http://www.GOOgle.com/", "www.google.com/"),
        ("http://www.google.com.../", "www.google.com/"),
        ("http://.www..google.com./x", "www.google.com/x"),
        (
            "http://www.google.com/foo\tbar\rbaz\n2",
            "www.google.com/foobarbaz2",
        ),
        ("http://www.google.com/q?", "www.google.com/q"),
        ("http://www.google.com/q?r?", "www.google.com/q?r?"),
        ("http://www.google.com/q?r?s", "www.google.com/q?r?s"),
        ("http://evil.com/foo#bar#baz", "evil.com/foo"),
        ("http://evil.com/foo;", "evil.com/foo;"),
        ("http://evil.com/foo?bar;", "evil.com/foo?bar;"),
        ("http://notrailingslash.com", "notrailingslash.com/"),
        ("http://www.gotaport.com:1234/", "www.gotaport.com/"),
        ("  http://www.google.com/  ", "www.google.com/"),
        ("https://www.securesite.com/", "www.securesite.com/"),
        ("http://host.com/ab%23cd", "host.com/ab%23cd"),
        (
            "http://host.com//twoslashes?more//slashes",
            "host.com/twoslashes?more//slashes",
        ),
        ("http://user:pass@host.com/x", "host.com/x"),
        ("http://host.com/a b", "host.com/a%20b"),
    ] {
        assert_eq!(canonical(address), expected, "{address}");
    }
    assert_eq!(
        canonical_host("https://Example.COM./a"),
        Some("example.com".into())
    );
    assert_eq!(canonical_host("sid://settings"), None);
}

#[test]
fn a_feed_is_read_a_line_at_a_time() {
    let malware = "\u{feff}# URLhaus\n\n   \nhttp://evil.example/a/b.exe\r\nhttps://Evil.Example:8080/c.exe?x=1#frag\n\
                   bare.example/payload\nhxxp://defanged.example/\nftp://old.example/file\n\
                   http://192.168.1.5/lan\nhttp://localhost/dev\nhttp://[::1]/v6\nnot an address\n";
    let list = built("", malware);
    // The lines that are web addresses of the internet: evil.example twice, and the bare
    // host and path. The rest is a scheme no browser opens, this network, or no address.
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.lookup("http://evil.example/a/b.exe"),
        Some(Threat::Malware)
    );
    assert_eq!(
        list.lookup("https://evil.example/c.exe?x=1"),
        Some(Threat::Malware)
    );
    assert_eq!(
        list.lookup("http://bare.example/payload"),
        Some(Threat::Malware)
    );
    assert_eq!(list.lookup("http://defanged.example/"), None);
    assert_eq!(list.lookup("http://old.example/file"), None);
}

#[test]
fn a_page_is_found_by_what_the_list_says_about_it() {
    let list = built(
        "http://phish.example/\nhttp://kit.example/login/index.php\nhttp://pay.example/a?id=1\n",
        "http://files.example/dropper/\nhttp://shared.example/user/mal.exe\n1.2.3.4/bin\n",
    );
    // A whole site: its pages, its subdomains.
    assert_eq!(
        list.lookup("https://phish.example/anything?x=1"),
        Some(Threat::Phishing)
    );
    assert_eq!(
        list.lookup("https://www.phish.example/"),
        Some(Threat::Phishing)
    );
    assert_eq!(
        list.lookup("https://a.b.phish.example/x/y"),
        Some(Threat::Phishing)
    );
    assert_eq!(list.lookup("https://notphish.example/"), None);
    assert_eq!(list.lookup("https://example/"), None);
    // One page, with or without a query.
    assert_eq!(
        list.lookup("http://kit.example/login/index.php"),
        Some(Threat::Phishing)
    );
    assert_eq!(
        list.lookup("http://kit.example/login/index.php?s=9"),
        Some(Threat::Phishing)
    );
    assert_eq!(list.lookup("http://kit.example/"), None);
    assert_eq!(list.lookup("http://kit.example/login/"), None);
    // An entry with a query is that query only.
    assert_eq!(
        list.lookup("http://pay.example/a?id=1"),
        Some(Threat::Phishing)
    );
    assert_eq!(list.lookup("http://pay.example/a?id=2"), None);
    assert_eq!(list.lookup("http://pay.example/a"), None);
    // A folder, and what is in it.
    assert_eq!(
        list.lookup("http://files.example/dropper/x.exe"),
        Some(Threat::Malware)
    );
    assert_eq!(
        list.lookup("http://files.example/dropper/deep/er/x"),
        Some(Threat::Malware)
    );
    assert_eq!(list.lookup("http://files.example/other/x.exe"), None);
    // A file on a site that is fine as a whole.
    assert_eq!(
        list.lookup("http://shared.example/user/mal.exe"),
        Some(Threat::Malware)
    );
    assert_eq!(list.lookup("http://shared.example/"), None);
    assert_eq!(list.lookup("http://shared.example/user/"), None);
    // The same address written otherwise.
    assert_eq!(
        list.lookup("HTTP://Kit.Example./login/./index.php"),
        Some(Threat::Phishing)
    );
    assert_eq!(
        list.lookup("http://kit.example/login/%69ndex.php"),
        Some(Threat::Phishing)
    );
    assert_eq!(
        list.lookup("http://1.2.3.4:8000/bin"),
        Some(Threat::Malware)
    );
    assert_eq!(list.lookup("http://0x01.2.3.4/bin"), Some(Threat::Malware));
    // Both kinds on one address: the worse.
    let both = built("a.example/x", "a.example/x");
    assert_eq!(both.lookup("http://a.example/x"), Some(Threat::Malware));
}

#[test]
fn nothing_but_web_addresses_of_the_internet_is_looked_up() {
    let list = built(
        "http://localhost/\nhttp://intranet/\nhttp://10.0.0.1/\nhttp://printer.local/\nhttp://example.org/\n",
        "",
    );
    assert_eq!(list.len(), 1, "an entry of this network is not kept");
    for address in [
        "sid://settings/privacy",
        "sid://warning?threat=phishing&address=http%3A%2F%2Fexample.org%2F",
        "about:blank",
        "file:///etc/hosts",
        "data:text/html,example.org",
        "javascript:alert(1)",
        "ftp://example.org/",
        "http://localhost:3000/",
        "http://app.localhost/",
        "http://intranet/",
        "http://printer.local/",
        "http://127.0.0.1/",
        "http://10.1.2.3/",
        "http://172.16.0.9/",
        "http://192.168.0.2/",
        "http://169.254.1.1/",
        "http://100.64.0.1/",
        "http://[::1]/",
        "not an address",
        "",
    ] {
        assert_eq!(list.lookup(address), None, "{address}");
    }
    assert_eq!(list.lookup("http://example.org/"), Some(Threat::Phishing));
    // The names of this network are not looked up even when a list says them.
    let local = ThreatList::from_feeds([("x", Threat::Malware)]);
    assert!(local.is_empty());
    assert_eq!(ThreatList::default().lookup("http://example.org/"), None);
}

#[test]
fn a_big_feed_stays_small_and_quick() {
    let feed: String = (0..60_000)
        .map(|index| format!("http://host{index}.example/path/{index}.exe\n"))
        .collect();
    let list = ThreatList::from_feeds([(feed.as_str(), Threat::Malware)]);
    assert_eq!(list.len(), 60_000);
    assert!(list.entries.capacity() * 8 <= 60_000 * 8 + 4_096);
    assert_eq!(
        list.lookup("http://host59999.example/path/59999.exe"),
        Some(Threat::Malware)
    );
    assert_eq!(list.lookup("http://host60000.example/path/60000.exe"), None);
    // A long address is read in part, not at length.
    let long = format!("http://host1.example/path/1.exe?{}", "%25".repeat(200_000));
    assert_eq!(list.lookup(&long), Some(Threat::Malware));
}

#[test]
fn the_warning_page_carries_the_address_it_stands_for() {
    let address = "https://evil.example/login?next=a%20b&x=é#frag";
    let warning = warning_address(address, Threat::Phishing);
    assert!(warning.starts_with("sid://warning?threat=phishing&address="));
    let query = warning.split_once('?').unwrap().1;
    let details = warning_details(query).unwrap();
    assert_eq!(details.threat, Threat::Phishing);
    assert_eq!(
        details.address.as_deref(),
        Some(Url::parse(address).unwrap().as_str())
    );
    assert_eq!(details.host, "evil.example");
    // The page opens: a long address is more than a settings page's address may be.
    let long = format!("https://evil.example/{}", "a".repeat(3_000));
    let warning = warning_address(&long, Threat::Malware);
    assert!(
        matches!(crate::route(&warning), Some(crate::Route::Page(url)) if url.host == "warning")
    );
    assert_eq!(crate::navigation_address(&warning), Some(warning.clone()));
    let details = warning_details(warning.split_once('?').unwrap().1).unwrap();
    assert_eq!(details.address.as_deref(), Some(long.as_str()));
    // Too long to carry: the host stays.
    let huge = format!("https://evil.example/{}", "a".repeat(WARNING_QUERY_LIMIT));
    let warning = warning_address(&huge, Threat::Malware);
    assert!(crate::route(&warning).is_some());
    let details = warning_details(warning.split_once('?').unwrap().1).unwrap();
    assert_eq!(details.address, None);
    assert_eq!(details.host, "evil.example");
    assert_eq!(details.threat, Threat::Malware);
}

#[test]
fn a_warning_pages_address_is_read_with_care() {
    assert_eq!(warning_details(""), None);
    assert_eq!(warning_details("threat=phishing"), None);
    assert_eq!(warning_details("threat=other&host=a.example"), None);
    assert_eq!(warning_details("threat=malware&host=a.example%2Fx"), None);
    // Not a web address: it is not offered to go on to.
    let details =
        warning_details("threat=malware&address=javascript%3Aalert(1)&host=a.example").unwrap();
    assert_eq!(details.address, None);
    assert_eq!(details.host, "a.example");
    // Other pages keep their short queries.
    let settings = format!("sid://settings/history?q={}", "a".repeat(250));
    assert_eq!(crate::route(&settings), None);
}
