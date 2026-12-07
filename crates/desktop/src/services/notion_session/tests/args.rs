use serde_json::json;

use super::super::args::{notion_id, optional_text, page_url, required_text};

const DASHED: &str = "42ffe99a-5d3f-81ff-a2f3-facd7d6348a3";
const COMPACT: &str = "42ffe99a5d3f81ffa2f3facd7d6348a3";

#[test]
fn ids_and_page_links_are_accepted_and_nothing_else() {
    let accepted = [
        COMPACT.to_owned(),
        DASHED.to_owned(),
        COMPACT.to_uppercase(),
        format!("https://www.notion.so/Sid-vs-{COMPACT}"),
        format!("https://app.notion.com/p/Sid-vs-{COMPACT}?pvs=4#section"),
        format!("https://www.notion.so/workspace/{COMPACT}?v=abc"),
        format!("https://notion.so/{COMPACT}"),
        format!("  https://www.notion.com/{COMPACT}  "),
    ];
    for text in accepted {
        let found = notion_id(&json!({ "page_id": text }), "page_id");
        assert_eq!(found.as_deref(), Ok(DASHED), "{text}");
    }
    let rejected = [
        "../users/me".to_owned(),
        String::new(),
        "   ".to_owned(),
        "12345".to_owned(),
        COMPACT[1..].to_owned(),
        format!("{COMPACT}0"),
        format!("https://evil.example/Sid-{COMPACT}"),
        format!("https://www.notion.so.evil.example/Sid-{COMPACT}"),
        format!("https://user@www.notion.so/Sid-{COMPACT}"),
        format!("http://www.notion.so/Sid-{COMPACT}"),
        format!("https://www.notion.so/Sid{COMPACT}"),
        format!("https://www.notion.so/Sid-vs-z{}", &COMPACT[1..]),
        "https://www.notion.so".to_owned(),
        "https://www.notion.so/".to_owned(),
        format!("https://www.notion.so/api/v3/{COMPACT}/../users"),
    ];
    for text in rejected {
        let error = notion_id(&json!({ "page_id": text }), "page_id").unwrap_err();
        assert!(error.starts_with("Provide a "), "{text}: {error}");
        if !text.trim().is_empty() {
            assert!(
                error.starts_with("Provide a Notion ID for page_id"),
                "{text}: {error}"
            );
        }
    }
    assert!(notion_id(&json!({}), "page_id").is_err());
    assert!(notion_id(&json!({ "page_id": 5 }), "page_id").is_err());
}

#[test]
fn page_addresses_use_the_compact_id() {
    assert_eq!(page_url(DASHED), format!("https://www.notion.so/{COMPACT}"));
}

#[test]
fn text_arguments_are_checked_for_size_and_kind() {
    let args = json!({ "title": "  ", "long": "x".repeat(11), "query": null, "n": 1 });
    assert!(required_text(&args, "title", 10).is_err());
    assert!(required_text(&args, "long", 10).is_err());
    assert!(required_text(&args, "missing", 10).is_err());
    assert_eq!(required_text(&json!({ "t": "ok" }), "t", 10), Ok("ok"));
    assert_eq!(optional_text(&args, "query", 10), Ok(None));
    assert_eq!(optional_text(&args, "missing", 10), Ok(None));
    assert!(optional_text(&args, "long", 10).is_err());
    assert!(optional_text(&args, "n", 10).is_err());
    assert_eq!(optional_text(&json!({ "q": "" }), "q", 10), Ok(Some("")));
}
