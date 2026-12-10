use serde_json::json;

use super::web_address;

#[test]
fn programs_open_only_web_pages() {
    assert_eq!(
        web_address(&json!("example.com")).as_deref(),
        Some("https://example.com/")
    );
    assert!(web_address(&json!("sid://settings")).is_none());
    assert!(web_address(&json!("file:///etc/passwd")).is_none());
    assert!(web_address(&json!("javascript:alert(1)")).is_none());
    assert!(web_address(&json!(4)).is_none());
}
