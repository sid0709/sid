use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const OPTIONS: [(&str, &str); 5] = [
    ("1", "Last hour"),
    ("24", "Last 24 hours"),
    ("168", "Last 7 days"),
    ("672", "Last 4 weeks"),
    ("0", "All time"),
];

pub(super) fn cutoff(value: &str) -> Result<Option<u64>, ()> {
    if value == "0" {
        return Ok(None);
    }
    if !OPTIONS.iter().any(|(key, _)| *key == value) {
        return Err(());
    }
    let hours: u64 = value.parse().map_err(|_| ())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ())?;
    Ok(Some(now.as_secs().saturating_sub(hours * 3600)))
}
