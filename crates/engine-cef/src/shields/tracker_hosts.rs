use std::{collections::HashSet, fs::File, io::Read as _, path::Path, sync::RwLock};

static HOSTS: RwLock<Option<HashSet<String>>> = RwLock::new(None);

pub(super) fn load(folder: &Path) {
    let mut text = String::new();
    let maximum = 32 * 1024 * 1024;
    let read = File::open(folder.join("easyprivacy.txt"))
        .and_then(|file| file.take(maximum + 1).read_to_string(&mut text));
    if read.is_ok_and(|length| length as u64 <= maximum) {
        let parsed = domains(&text);
        if !parsed.is_empty() {
            *HOSTS.write().unwrap_or_else(|error| error.into_inner()) = Some(parsed);
        }
    }
}

/// The SOCKS connection supplies a host only. Use EasyPrivacy's domain-wide rules and skip
/// rules that depend on a path, request type, or page's origin. None until the list loads.
pub fn tracker_host(host: &str) -> Option<bool> {
    let hosts = HOSTS.read().unwrap_or_else(|error| error.into_inner());
    Some(matches_host(hosts.as_ref()?, host))
}

fn domains(list: &str) -> HashSet<String> {
    list.lines()
        .filter_map(|line| {
            let (host, suffix) = line.trim().strip_prefix("||")?.split_once('^')?;
            if !matches!(suffix, "" | "$third-party" | "$3p" | "$all")
                || !host.contains('.')
                || host.len() > 253
            {
                return None;
            }
            host.split('.')
                .all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && label
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                })
                .then(|| host.to_ascii_lowercase())
        })
        .collect()
}

fn matches_host(hosts: &HashSet<String>, host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let mut name = host.as_str();
    loop {
        if hosts.contains(name) {
            return true;
        }
        let Some((_, parent)) = name.split_once('.') else {
            return false;
        };
        name = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_wide_tracker_rules_match_by_label_boundary() {
        let hosts = domains(
            "||track.example^\n||third.example^$third-party\n||path.example/s^\n||dest.example^$script\n@@||allowed.example^\n",
        );
        assert!(matches_host(&hosts, "Node.Track.Example."));
        assert!(matches_host(&hosts, "third.example"));
        assert!(!matches_host(&hosts, "nottrack.example"));
        assert!(!matches_host(&hosts, "path.example"));
        assert!(!matches_host(&hosts, "dest.example"));
        assert!(!matches_host(&hosts, "allowed.example"));
    }
}
