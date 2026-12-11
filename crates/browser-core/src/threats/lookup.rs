//! The expressions an address could be listed under, and their hash.

use super::*;

/// The most host names an address is looked up under: its own, then those with the last five
/// components or fewer, down to two.
const HOST_SUFFIXES: usize = 5;
/// The most paths formed from the folders of an address: the root and three folders down.
const PATH_PREFIXES: usize = 4;

/// What a feed's address is listed as: its host and path, and its query when it has one.
pub(super) fn entry_expression(parts: &Parts) -> String {
    match &parts.query {
        Some(query) => format!("{}{}?{query}", parts.host, parts.path),
        None => format!("{}{}", parts.host, parts.path),
    }
}

/// Every expression the address could be listed under: up to five hosts times up to six paths.
pub(super) fn expressions(parts: &Parts) -> Vec<String> {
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
pub(super) fn hash(expression: &str) -> u64 {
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
