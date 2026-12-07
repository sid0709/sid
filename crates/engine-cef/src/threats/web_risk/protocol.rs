use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read as _, Write as _},
    path::Path,
    time::Duration,
};

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
};
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use url::Url;
use zeroize::Zeroizing;

use super::{Hash, Problem, ThreatType};
use crate::ProxyRoute;

pub(super) const LIMIT: usize = 1 << 20;
const DIFF_LIMIT: u64 = 48 * 1024 * 1024;
const LOOKUP_LIMIT: u64 = 256 * 1024;
const ORIGIN: &str = "https://webrisk.googleapis.com/";

pub(super) struct Client {
    key: Zeroizing<String>,
    base: Url,
    route: ProxyRoute,
    diff: ureq::Agent,
    lookup: ureq::Agent,
}

impl Client {
    pub(super) fn new(key: Zeroizing<String>) -> Self {
        let base = Url::parse(ORIGIN).expect("Web Risk origin");
        Self::at(key, base)
    }

    fn at(key: Zeroizing<String>, base: Url) -> Self {
        Self {
            key,
            base,
            route: ProxyRoute::Direct,
            diff: agent(ProxyRoute::Direct, Duration::from_secs(20)),
            lookup: agent(ProxyRoute::Direct, Duration::from_secs(2)),
        }
    }

    pub(super) fn set_route(&mut self, route: ProxyRoute) {
        if route != self.route {
            self.route = route;
            self.diff = agent(route, Duration::from_secs(20));
            self.lookup = agent(route, Duration::from_secs(2));
        }
    }

    pub(super) fn update(&self, list: ThreatType, token: &str) -> Result<Diff, Problem> {
        let mut url = self.endpoint("/v1/threatLists:computeDiff");
        url.query_pairs_mut()
            .append_pair("threatType", list.key())
            .append_pair("constraints.maxDatabaseEntries", &LIMIT.to_string())
            .append_pair("constraints.supportedCompressions", "RAW");
        if !token.is_empty() {
            let bytes = base64_bytes(token)?;
            url.query_pairs_mut()
                .append_pair("versionToken", &URL_SAFE.encode(bytes));
        }
        self.get(&self.diff, &url, DIFF_LIMIT)
    }

    pub(super) fn search(&self, list: ThreatType, prefix: &[u8]) -> Result<SearchResults, Problem> {
        let mut url = self.endpoint("/v1/hashes:search");
        url.query_pairs_mut()
            .append_pair("threatTypes", list.key())
            .append_pair("hashPrefix", &URL_SAFE.encode(prefix));
        let result = self.get::<SearchResponse>(&self.lookup, &url, LOOKUP_LIMIT)?;
        result.validate(list, prefix)
    }

    fn endpoint(&self, path: &str) -> Url {
        let mut url = self.base.clone();
        url.set_path(path);
        url
    }

    fn get<T: DeserializeOwned>(
        &self,
        agent: &ureq::Agent,
        url: &Url,
        limit: u64,
    ) -> Result<T, Problem> {
        if self.route == ProxyRoute::Pending {
            return Err(Problem::Network);
        }
        let mut response = agent
            .get(url.as_str())
            .header("x-goog-api-key", self.key.as_str())
            .call()
            .map_err(|_| Problem::Network)?;
        if response.status() != 200 {
            return Err(match response.status().as_u16() {
                401 | 403 => Problem::Credentials,
                429 => Problem::Quota,
                _ => Problem::Network,
            });
        }
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit + 1)
            .read_to_end(&mut body)
            .map_err(|_| Problem::Network)?;
        if body.len() as u64 > limit {
            return Err(Problem::Response);
        }
        serde_json::from_slice(&body).map_err(|_| Problem::Response)
    }
}

fn agent(route: ProxyRoute, timeout: Duration) -> ureq::Agent {
    agent_config(route, timeout).into()
}

fn agent_config(route: ProxyRoute, timeout: Duration) -> ureq::config::Config {
    let mut config = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .http_status_as_error(false);
    if let ProxyRoute::Relay(port) | ProxyRoute::Protection(port) = route {
        config = config.proxy(Some(
            ureq::Proxy::new(&format!("socks5h://127.0.0.1:{port}"))
                .expect("valid loopback SOCKS proxy"),
        ));
    }
    config.build()
}

#[derive(Default)]
pub(super) struct List {
    pub(super) version_token: String,
    pub(super) recommended_next_diff: u64,
    pub(super) minimum_next_diff: u64,
    pub(super) prefixes: Vec<Box<[u8]>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Diff {
    response_type: ResponseType,
    #[serde(default)]
    additions: Additions,
    #[serde(default)]
    removals: Removals,
    new_version_token: String,
    checksum: Checksum,
    recommended_next_diff: Option<String>,
    minimum_wait_duration: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ResponseType {
    Reset,
    Diff,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Additions {
    #[serde(default)]
    raw_hashes: Vec<RawHashes>,
    rice_hashes: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawHashes {
    prefix_size: usize,
    #[serde(default)]
    raw_hashes: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Removals {
    #[serde(default)]
    raw_indices: Indices,
    rice_indices: Option<serde_json::Value>,
}

#[derive(Default, Deserialize)]
struct Indices {
    #[serde(default)]
    indices: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
struct Checksum {
    sha256: String,
}

impl Diff {
    pub(super) fn apply(self, list: &List, now: u64) -> Result<List, Problem> {
        if self.additions.rice_hashes.is_some() || self.removals.rice_indices.is_some() {
            return Err(Problem::Response);
        }
        let old = match self.response_type {
            ResponseType::Reset => &[][..],
            ResponseType::Diff if !list.version_token.is_empty() => list.prefixes.as_slice(),
            ResponseType::Diff => return Err(Problem::Response),
        };
        let removed = self.removals.raw_indices.indices;
        if removed.last().is_some_and(|index| *index >= old.len())
            || removed.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(Problem::Response);
        }
        let mut removed = removed.into_iter().peekable();
        let mut prefixes = Vec::new();
        for (index, prefix) in old.iter().enumerate() {
            if removed.peek() == Some(&index) {
                removed.next();
            } else {
                prefixes.push(prefix.clone());
            }
        }
        let minimum_next_diff =
            now.saturating_add(minimum_wait(self.minimum_wait_duration.as_deref())?);
        let next = self
            .recommended_next_diff
            .as_deref()
            .map(timestamp)
            .transpose()?
            .unwrap_or_else(|| now.saturating_add(30 * 60))
            .max(now.saturating_add(60))
            .max(minimum_next_diff);
        validated_list(
            prefixes,
            self.additions.raw_hashes,
            self.new_version_token,
            next,
            minimum_next_diff,
            &self.checksum,
        )
    }
}

fn validated_list(
    mut prefixes: Vec<Box<[u8]>>,
    groups: Vec<RawHashes>,
    token: String,
    next: u64,
    minimum_next_diff: u64,
    checksum: &Checksum,
) -> Result<List, Problem> {
    if token.is_empty() || token.len() > 16 * 1024 || base64_bytes(&token)?.is_empty() {
        return Err(Problem::Response);
    }
    for group in groups {
        let bytes = base64_bytes(&group.raw_hashes)?;
        let size = group.prefix_size;
        if !(4..=32).contains(&size)
            || bytes.len() % size != 0
            || prefixes.len() + bytes.len() / size > LIMIT
        {
            return Err(Problem::Response);
        }
        prefixes.extend(bytes.chunks_exact(size).map(Box::<[u8]>::from));
    }
    prefixes.sort_unstable();
    if prefixes.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(Problem::Response);
    }
    if base64_bytes(&checksum.sha256)?.as_slice() != digest(&prefixes).as_ref() {
        return Err(Problem::Checksum);
    }
    Ok(List {
        version_token: token,
        recommended_next_diff: next,
        minimum_next_diff,
        prefixes,
    })
}

fn digest(prefixes: &[Box<[u8]>]) -> ring::digest::Digest {
    let mut hash = Context::new(&SHA256);
    for prefix in prefixes {
        hash.update(prefix);
    }
    hash.finish()
}

#[derive(Serialize, Deserialize)]
struct StoredList {
    version_token: String,
    recommended_next_diff: u64,
    #[serde(default)]
    minimum_next_diff: u64,
    groups: Vec<RawHashes>,
    checksum: Checksum,
}

pub(super) fn read(path: &Path) -> Option<List> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > DIFF_LIMIT {
        return None;
    }
    let kept: StoredList = serde_json::from_reader(file.take(DIFF_LIMIT + 1)).ok()?;
    validated_list(
        Vec::new(),
        kept.groups,
        kept.version_token,
        kept.recommended_next_diff,
        kept.minimum_next_diff,
        &kept.checksum,
    )
    .ok()
}

pub(super) fn write(path: &Path, list: &List) -> Result<(), Problem> {
    let parent = path.parent().ok_or(Problem::Storage)?;
    std::fs::create_dir_all(parent).map_err(|_| Problem::Storage)?;
    let mut groups = BTreeMap::<usize, Vec<u8>>::new();
    for prefix in &list.prefixes {
        groups
            .entry(prefix.len())
            .or_default()
            .extend_from_slice(prefix);
    }
    let kept = StoredList {
        version_token: list.version_token.clone(),
        recommended_next_diff: list.recommended_next_diff,
        minimum_next_diff: list.minimum_next_diff,
        groups: groups
            .into_iter()
            .map(|(prefix_size, bytes)| RawHashes {
                prefix_size,
                raw_hashes: STANDARD.encode(bytes),
            })
            .collect(),
        checksum: Checksum {
            sha256: STANDARD.encode(digest(&list.prefixes).as_ref()),
        },
    };
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|_| Problem::Storage)?;
    serde_json::to_writer(&mut file, &kept).map_err(|_| Problem::Storage)?;
    file.flush().map_err(|_| Problem::Storage)?;
    file.persist(path).map_err(|_| Problem::Storage)?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    #[serde(default)]
    threats: Vec<ThreatHash>,
    negative_expire_time: Option<String>,
    minimum_wait_duration: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThreatHash {
    threat_types: Vec<String>,
    hash: String,
    expire_time: String,
}

pub(super) struct SearchResults {
    pub(super) hits: Vec<(Hash, u64)>,
    pub(super) negative_expires: u64,
    pub(super) minimum_wait: u64,
}

impl SearchResponse {
    fn validate(self, list: ThreatType, prefix: &[u8]) -> Result<SearchResults, Problem> {
        let mut hits = Vec::new();
        for item in self.threats {
            if !item.threat_types.iter().any(|kind| kind == list.key()) {
                continue;
            }
            let hash: Hash = base64_bytes(&item.hash)?
                .try_into()
                .map_err(|_| Problem::Response)?;
            if !hash.starts_with(prefix) {
                return Err(Problem::Response);
            }
            hits.push((hash, timestamp(&item.expire_time)?));
        }
        let negative_expires = self
            .negative_expire_time
            .as_deref()
            .map(timestamp)
            .transpose()?
            .unwrap_or_default();
        Ok(SearchResults {
            hits,
            negative_expires,
            minimum_wait: minimum_wait(self.minimum_wait_duration.as_deref())?,
        })
    }
}

fn minimum_wait(duration: Option<&str>) -> Result<u64, Problem> {
    let Some(duration) = duration else {
        return Ok(0);
    };
    let seconds = duration
        .strip_suffix('s')
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .ok_or(Problem::Response)?;
    Ok(seconds.ceil() as u64)
}

fn base64_bytes(text: &str) -> Result<Vec<u8>, Problem> {
    [STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD]
        .into_iter()
        .find_map(|engine| engine.decode(text).ok())
        .ok_or(Problem::Response)
}

fn timestamp(text: &str) -> Result<u64, Problem> {
    let time = OffsetDateTime::parse(text, &Rfc3339).map_err(|_| Problem::Response)?;
    time.unix_timestamp()
        .try_into()
        .map_err(|_| Problem::Response)
}

#[cfg(test)]
mod tests;
