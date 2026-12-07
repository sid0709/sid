//! What a tool call is asked to read or write, checked before any request is made.

use serde_json::Value;

/// The hosts a Notion page link may be on.
const HOSTS: [&str; 4] = [
    "www.notion.so",
    "notion.so",
    "app.notion.com",
    "www.notion.com",
];

pub(super) fn required_text<'a>(
    args: &'a Value,
    field: &str,
    max: usize,
) -> Result<&'a str, String> {
    args[field]
        .as_str()
        .filter(|text| !text.trim().is_empty() && text.len() <= max)
        .ok_or_else(|| format!("Provide a nonempty {field} of at most {max} bytes."))
}

/// Text that may be left out. Present but not text, or too long, is an error.
pub(super) fn optional_text<'a>(
    args: &'a Value,
    field: &str,
    max: usize,
) -> Result<Option<&'a str>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.len() <= max => Ok(Some(text)),
        Some(_) => Err(format!("{field} must be text of at most {max} bytes.")),
    }
}

/// The Notion ID in `field`, as a lowercase dashed UUID. Accepts the ID itself, in either form,
/// or a link to a page on notion.so or notion.com.
pub(super) fn notion_id(args: &Value, field: &str) -> Result<String, String> {
    parse_id(required_text(args, field, 2048)?).ok_or_else(|| {
        format!("Provide a Notion ID for {field}: a 32-character ID or a notion.so page link.")
    })
}

fn parse_id(text: &str) -> Option<String> {
    let text = text.trim();
    bare_id(text).or_else(|| link_id(text))
}

fn bare_id(text: &str) -> Option<String> {
    let compact = match text.len() {
        32 => text.to_owned(),
        36 => {
            let dashes = [8, 13, 18, 23];
            let shaped = text
                .bytes()
                .enumerate()
                .all(|(at, byte)| (byte == b'-') == dashes.contains(&at));
            if !shaped {
                return None;
            }
            text.replace('-', "")
        }
        _ => return None,
    };
    compact
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit())
        .then(|| dashed(&compact.to_ascii_lowercase()))
}

/// The ID a page link ends with: `https://www.notion.so/Title-<32 hex>`,
/// `https://app.notion.com/p/<32 hex>?v=...#...`.
fn link_id(text: &str) -> Option<String> {
    let rest = text.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if !HOSTS.contains(&host.to_ascii_lowercase().as_str()) {
        return None;
    }
    let path = path.split(['?', '#']).next()?;
    let last = path.rsplit('/').find(|segment| !segment.is_empty())?;
    let start = last.len().checked_sub(32)?;
    let tail = last.get(start..)?;
    let alone = start == 0 || last.as_bytes().get(start - 1) == Some(&b'-');
    (alone && tail.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| dashed(&tail.to_ascii_lowercase()))
}

fn dashed(compact: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        &compact[..8],
        &compact[8..12],
        &compact[12..16],
        &compact[16..20],
        &compact[20..]
    )
}

/// An ID without its dashes.
pub(super) fn compact(id: &str) -> String {
    id.replace('-', "")
}

/// The address Notion opens a page or block at.
pub(super) fn page_url(id: &str) -> String {
    format!("https://www.notion.so/{}", compact(id))
}
