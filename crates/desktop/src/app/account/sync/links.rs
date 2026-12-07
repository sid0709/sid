//! History and reading list: the records of a visit or a saved page, and the links they make.

use super::*;

pub(super) fn excluded(profile: &Profile, address: &str) -> bool {
    browser_core::shield_host(address)
        .is_some_and(|host| profile.preferences.history_text.excludes(&host))
}

pub(super) fn visit_records(profile: &Profile, ids: &RecordIds) -> Vec<PlainRecord> {
    let mut seen = HashSet::new();
    profile
        .history
        .iter()
        .filter_map(|entry| {
            if !web_url(&entry.url) || excluded(profile, &entry.url) || !seen.insert(&entry.url) {
                return None;
            }
            let last_visit = entry.visited_at.unwrap_or_default().saturating_mul(1000);
            HistoryRecord {
                url: entry.url.clone(),
                title: title(&entry.title),
                last_visit,
                visits: 1,
            }
            .to_record(
                ids.keyed(Collection::History, &entry.url),
                last_visit.max(1),
            )
            .ok()
        })
        .take(HISTORY_LIMIT)
        .collect()
}

pub(super) fn history(records: &[PlainRecord], profile: &Profile) -> Vec<Link> {
    let local = &profile.history;
    let mut result = links(records, local, |record| {
        let visit = HistoryRecord::from_record(record).ok()?;
        if excluded(profile, &visit.url) {
            return None;
        }
        Some((visit.url, visit.title, visit.last_visit))
    });
    result.extend(
        local
            .iter()
            .filter(|entry| !web_url(&entry.url) || excluded(profile, &entry.url))
            .cloned(),
    );
    result.sort_by_key(|entry| std::cmp::Reverse(entry.visited_at));
    result.truncate(HISTORY_LIMIT);
    result
}

pub(super) fn reading_list(records: &[PlainRecord], local: &[Link]) -> Vec<Link> {
    links(records, local, |record| {
        let item = ReadingListRecord::from_record(record).ok()?;
        Some((item.url, item.title, item.added_at))
    })
}

fn links(
    records: &[PlainRecord],
    local: &[Link],
    fields: impl Fn(&PlainRecord) -> Option<(String, String, u64)>,
) -> Vec<Link> {
    let mut records: Vec<_> = records.iter().collect();
    records.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    let local: HashMap<_, _> = local.iter().map(|link| (link.url.as_str(), link)).collect();
    let mut seen = HashSet::new();
    records
        .into_iter()
        .filter_map(|record| {
            let (url, label, epoch_ms) = fields(record)?;
            if !web_url(&url) || !seen.insert(url.clone()) {
                return None;
            }
            let mut link = local
                .get(url.as_str())
                .map_or_else(|| Link::new(&label, &url), |link| (*link).clone());
            link.title = title(&label);
            link.visited_at = (epoch_ms > 0).then_some(epoch_ms / 1000);
            Some(link)
        })
        .collect()
}
