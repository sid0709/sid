//! Dangerous sites: the addresses that public feeds name as phishing or malware, kept as
//! hashes, and the check of an address against them.
//!
//! The check follows Google's Safe Browsing. An address is cut into the expressions it could be
//! listed under, its host and the hosts above it with its path and the paths above it, so that an
//! entry for a whole site, a folder or one file matches what it covers and nothing else. It all
//! happens on this computer: no address is sent anywhere.

use std::{borrow::Cow, fmt, net::Ipv4Addr};

use url::{Host, Url};

/// The most host names an address is looked up under: its own, then those with the last five
/// components or fewer, down to two.
const HOST_SUFFIXES: usize = 5;
/// The most paths formed from the folders of an address: the root and three folders down.
const PATH_PREFIXES: usize = 4;
/// A line of a feed longer than this is not an address.
const LINE_LIMIT: usize = 4_096;
/// The longest path or query a lookup reads; what follows is ignored, so that a page cannot
/// make the check slow with an address of megabytes.
const PART_LIMIT: usize = 4_096;
/// The longest query of the page that warns about an address.
pub(crate) const WARNING_QUERY_LIMIT: usize = 8_192;

/// What a dangerous address is known for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threat {
    /// A page that pretends to be another to get passwords, payment details or other secrets.
    Phishing,
    /// A page or file that spreads harmful software.
    Malware,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreatSource {
    #[default]
    PublicFeeds,
    WebRisk {
        expires_at: u64,
    },
}

impl Threat {
    pub fn key(self) -> &'static str {
        match self {
            Self::Phishing => "phishing",
            Self::Malware => "malware",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "phishing" => Some(Self::Phishing),
            "malware" => Some(Self::Malware),
            _ => None,
        }
    }

    /// The lowest bit of a hash in the list: which kind of entry it is.
    fn bit(self) -> u64 {
        match self {
            Self::Phishing => 0,
            Self::Malware => 1,
        }
    }
}

/// The addresses of the feeds, as hashes: eight bytes each, sorted. A feed of tens of thousands
/// of addresses takes a few hundred kilobytes, and a lookup is a handful of binary searches.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ThreatList {
    entries: Vec<u64>,
}

impl fmt::Debug for ThreatList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThreatList")
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl ThreatList {
    /// The list of feeds, each a text of one address a line and what its addresses are. Lines
    /// that are blank, comments (`#`), or not a web address are skipped.
    pub fn from_feeds<'a>(feeds: impl IntoIterator<Item = (&'a str, Threat)>) -> Self {
        let mut entries = Vec::new();
        for (text, threat) in feeds {
            entries.extend(feed_entries(text, threat));
        }
        entries.sort_unstable();
        entries.dedup();
        entries.shrink_to_fit();
        Self { entries }
    }

    /// How many addresses the list holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// What `address` is known for, when the list has it or a site, folder or file above it.
    /// Only web addresses are looked up, and never those of this computer or its network.
    pub fn lookup(&self, address: &str) -> Option<Threat> {
        if self.entries.is_empty() {
            return None;
        }
        let parts = parts(address)?;
        if is_local(&parts) {
            return None;
        }
        let mut found = None;
        for expression in expressions(&parts) {
            let probe = hash(&expression) & !1;
            let first = self.entries.partition_point(|entry| *entry < probe);
            for entry in self.entries[first..]
                .iter()
                .take_while(|entry| **entry & !1 == probe)
            {
                if entry & 1 == Threat::Malware.bit() {
                    return Some(Threat::Malware);
                }
                found = Some(Threat::Phishing);
            }
        }
        found
    }
}

/// The hashes of a feed's addresses, with the kind in the lowest bit.
fn feed_entries(text: &str, threat: Threat) -> impl Iterator<Item = u64> + '_ {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(move |line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.len() > LINE_LIMIT {
                return None;
            }
            let token = line.split_whitespace().next()?;
            // A line may be a bare `host/path`.
            let address = if token.contains("://") {
                Cow::Borrowed(token)
            } else {
                Cow::Owned(format!("http://{token}"))
            };
            let parts = parts(&address)?;
            if is_local(&parts) {
                return None;
            }
            Some((hash(&entry_expression(&parts)) & !1) | threat.bit())
        })
}

/// An address as the lists see it: no scheme, port or credentials.
struct Parts {
    /// Lower case, with no dots at its ends or twice in a row; an IPv4 address in four numbers.
    host: String,
    ip: bool,
    /// Beginning with `/`, unescaped and escaped again, with no run of slashes.
    path: String,
    query: Option<String>,
}

/// The lists' form of a web address, or None for any other.
fn parts(address: &str) -> Option<Parts> {
    let cleaned: String = address
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let url = Url::parse(cleaned.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let (host, ip) = match url.host()? {
        Host::Domain(domain) => {
            let labels: Vec<&str> = domain
                .split('.')
                .filter(|label| !label.is_empty())
                .collect();
            if labels.is_empty() {
                return None;
            }
            (labels.join("."), false)
        }
        Host::Ipv4(address) => (address.to_string(), true),
        // The feeds hold no IPv6 hosts.
        Host::Ipv6(_) => return None,
    };
    let path = unescape(url.path(), true);
    let query = url
        .query()
        .filter(|query| !query.is_empty() && query.len() <= PART_LIMIT)
        .map(|query| unescape(query, false));
    Some(Parts {
        host,
        ip,
        path,
        query,
    })
}

/// The host a lookup uses for `address`, lower case and with no dot at its end. None unless
/// `address` is a web address.
pub fn canonical_host(address: &str) -> Option<String> {
    parts(address).map(|parts| parts.host)
}

/// Whether the address is this computer's or its network's, where nothing is looked up: a
/// name with no dot, `localhost` and the names networks keep for themselves, and the loopback,
/// private, link-local and shared addresses.
fn is_local(parts: &Parts) -> bool {
    if parts.ip {
        return parts.host.parse::<Ipv4Addr>().is_ok_and(|ip| {
            let [first, second, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || (first == 100 && (64..128).contains(&second))
        });
    }
    let host = parts.host.as_str();
    !host.contains('.')
        || [".localhost", ".local", ".internal", ".lan", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

/// Unescapes percent-escapes until none is left, as Safe Browsing does, and escapes what a
/// list could not hold: control characters, space, `#`, `%` and what is not ASCII. Slashes
/// that follow each other are one in a path.
fn unescape(text: &str, path: bool) -> String {
    let mut bytes: Vec<u8> = text.bytes().take(PART_LIMIT).collect();
    // Every pass that changes the text shortens it; the passes are counted all the same, for
    // an address made of nothing but escapes of escapes.
    for _ in 0..32 {
        let Some(next) = unescape_once(&bytes) else {
            break;
        };
        bytes = next;
    }
    let mut out = String::with_capacity(bytes.len());
    let mut slash = false;
    for byte in bytes {
        if path && byte == b'/' {
            if slash {
                continue;
            }
            slash = true;
        } else {
            slash = false;
        }
        if !(33..127).contains(&byte) || byte == b'#' || byte == b'%' {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(char::from(byte));
        }
    }
    out
}

/// `bytes` with each valid `%XX` replaced, or None when there was none.
fn unescape_once(bytes: &[u8]) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut changed = false;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).copied().and_then(digit),
                bytes.get(index + 2).copied().and_then(digit),
            )
        {
            out.push((high * 16 + low) as u8);
            changed = true;
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    changed.then_some(out)
}

/// What a feed's address is listed as: its host and path, and its query when it has one.
fn entry_expression(parts: &Parts) -> String {
    match &parts.query {
        Some(query) => format!("{}{}?{query}", parts.host, parts.path),
        None => format!("{}{}", parts.host, parts.path),
    }
}

/// Every expression the address could be listed under: up to five hosts times up to six paths.
fn expressions(parts: &Parts) -> Vec<String> {
    let hosts = host_candidates(&parts.host, parts.ip);
    let paths = path_candidates(&parts.path, parts.query.as_deref());
    let mut out = Vec::with_capacity(hosts.len() * paths.len());
    for host in hosts {
        for path in &paths {
            out.push(format!("{host}{path}"));
        }
    }
    out
}

/// The bounded, canonical public-web expressions for the Web Risk Update API.
pub fn threat_expressions(address: &str) -> Vec<String> {
    if address.len() > PART_LIMIT {
        return Vec::new();
    }
    let Some(mut parts) = parts(address).filter(|parts| !is_local(parts)) else {
        return Vec::new();
    };
    // URL parsing has already handled ordinary dot segments. Recheck after decoding, for
    // example when a separator arrived as an escaped slash.
    if parts
        .path
        .split('/')
        .any(|segment| matches!(segment, "." | ".."))
    {
        parts.path = normalize_path(&parts.path);
    }
    if address
        .trim()
        .split('#')
        .next()
        .and_then(|url| url.split_once('?'))
        .is_some_and(|(_, query)| query.is_empty())
    {
        parts.query = Some(String::new());
    }
    expressions(&parts)
}

fn normalize_path(path: &str) -> String {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            ".." => {
                segments.pop();
            }
            "." | "" => {}
            segment => segments.push(segment),
        }
    }
    let mut canonical = format!("/{}", segments.join("/"));
    if !segments.is_empty()
        && (path.ends_with('/') || path.ends_with("/.") || path.ends_with("/.."))
    {
        canonical.push('/');
    }
    canonical
}

/// The host, then the last five components of it and each shorter by its first, down to two:
/// the top-level domain alone is no site. An IP address stands alone.
fn host_candidates(host: &str, ip: bool) -> Vec<&str> {
    let mut hosts = vec![host];
    if ip {
        return hosts;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let count = labels.len();
    for take in (2..=count.min(HOST_SUFFIXES)).rev() {
        if take < count {
            let skipped: usize = labels[..count - take]
                .iter()
                .map(|label| label.len() + 1)
                .sum();
            hosts.push(&host[skipped..]);
        }
    }
    hosts
}

/// The path with its query, the path alone, and the root and up to three folders down the path.
fn path_candidates(path: &str, query: Option<&str>) -> Vec<String> {
    let mut paths: Vec<String> = Vec::with_capacity(PATH_PREFIXES + 2);
    if let Some(query) = query {
        paths.push(format!("{path}?{query}"));
    }
    paths.push(path.to_owned());
    let mut folders: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if !path.ends_with('/') {
        // The last part is the page, not a folder.
        folders.pop();
    }
    let mut prefix = String::from("/");
    if !paths.contains(&prefix) {
        paths.push(prefix.clone());
    }
    for folder in folders.into_iter().take(PATH_PREFIXES - 1) {
        prefix.push_str(folder);
        prefix.push('/');
        if !paths.contains(&prefix) {
            paths.push(prefix.clone());
        }
    }
    paths
}

/// A 64-bit hash of an expression: FNV-1a, finished with MurmurHash3's mixing so that every bit
/// of the result depends on every byte. It is not kept anywhere, only compared, within one run.
fn hash(expression: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in expression.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    hash ^ (hash >> 33)
}

/// The address of the page that warns about `address`. It carries the address itself, so that
/// the page can be reloaded and restored with the session, and so that the person can go on to
/// it; an address too long to carry is named by its host alone.
pub fn warning_address(address: &str, threat: Threat) -> String {
    warning_address_from(address, threat, ThreatSource::PublicFeeds)
}

pub fn warning_address_from(address: &str, threat: Threat, source: ThreatSource) -> String {
    let query = |field, value| {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.extend_pairs([("threat", threat.key()), (field, value)]);
        if let ThreatSource::WebRisk { expires_at } = source {
            query.append_pair("web-risk-until", &expires_at.to_string());
        }
        query.finish()
    };
    let mut args = query("address", address);
    if args.len() > WARNING_QUERY_LIMIT {
        let host = canonical_host(address).unwrap_or_default();
        args = query("host", &host);
    }
    format!("sid://warning?{args}")
}

/// What the address of a warning page says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreatWarning {
    pub threat: Threat,
    pub source: ThreatSource,
    /// The address the person was headed to; none when it was too long to carry.
    pub address: Option<String>,
    pub host: String,
}

/// Reads the query of a warning page's address.
pub fn warning_details(query: &str) -> Option<ThreatWarning> {
    let (mut threat, mut address, mut host) = (None, None, None);
    let mut source = ThreatSource::PublicFeeds;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match &*key {
            "threat" => threat = Threat::from_key(&value),
            "address" => address = crate::web_address(&value),
            "host" => host = Some(value.into_owned()),
            "web-risk-until" => {
                source = ThreatSource::WebRisk {
                    expires_at: value.parse().ok()?,
                };
            }
            _ => {}
        }
    }
    let host = address
        .as_deref()
        .and_then(canonical_host)
        .or_else(|| host.filter(|host| valid_host(host)))?;
    Some(ThreatWarning {
        threat: threat?,
        source,
        address,
        host,
    })
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
}

#[cfg(test)]
mod tests {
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
}
