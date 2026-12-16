//! Opt-in Sheets access, restricted to a matching verified account in this profile.
//! Only the desktop sees OAuth tokens. Never follow redirects or resend writes.
use super::{SHEETS, http};
use crate::private_data::{Record, RecordKind, Store};
use serde_json::Value;
use sid_harness::browse::SheetRequest;

const BASE: &str = "https://sheets.googleapis.com/v4/spreadsheets";

fn endpoint(request: &SheetRequest) -> Result<String, String> {
    let (id, operation) = match request {
        SheetRequest::Create { .. } => return Ok(format!("{BASE}?fields=spreadsheetId")),
        SheetRequest::Read { id, .. } => (id, "batchGetByDataFilter"),
        SheetRequest::Update { id, .. } => (id, "batchUpdateByDataFilter"),
        _ => return Err("Expected a spreadsheet operation.".into()),
    };
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("Invalid spreadsheet id.".into());
    }
    Ok(format!("{BASE}/{id}/values:{operation}"))
}

pub(crate) fn request(store: &Store, request: &SheetRequest) -> Result<Value, String> {
    let rows = store.summaries()?;
    let mut linked = rows.iter().filter(|row| {
        row.kind == RecordKind::Google && row.detail.split_whitespace().any(|s| s == "Sheets")
    });
    let (email, body) = match request {
        SheetRequest::Available => return Ok(Value::Bool(linked.next().is_some())),
        SheetRequest::Linked { email } => {
            return Ok(Value::Bool(
                linked.any(|row| row.title.eq_ignore_ascii_case(email)),
            ));
        }
        SheetRequest::Create { email, body }
        | SheetRequest::Read { email, body, .. }
        | SheetRequest::Update { email, body, .. } => (email, body),
    };
    let missing = "Reconnect Sheets for the selected Google account.";
    let row = linked
        .find(|row| row.title.eq_ignore_ascii_case(email))
        .ok_or(missing)?;
    let Some(Record::Google(mut account)) = store.entry(&row.id)? else {
        return Err(missing.into());
    };
    if !account.has_scope(SHEETS) || !account.email.eq_ignore_ascii_case(email) {
        return Err(missing.into());
    }
    account.renew()?;
    if !account.has_scope(SHEETS) {
        return Err(missing.into());
    }
    let mut response = http::agent()
        .post(&endpoint(request)?)
        .header(
            "Authorization",
            &format!("Bearer {}", account.tokens.access),
        )
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(http::network)?;
    if !response.status().is_success() {
        return Err("Unexpected Google Sheets response.".into());
    }
    http::json_body(&mut response, 32 * 1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_fixed_sheets_endpoints_are_allowed() {
        let update = |id: &str| SheetRequest::Update {
            email: String::new(),
            id: id.into(),
            body: Value::Null,
        };
        assert_eq!(
            endpoint(&update("abc_-9")).unwrap(),
            format!("{BASE}/abc_-9/values:batchUpdateByDataFilter")
        );
        for bad in [
            "",
            "../drive",
            "id?key=x",
            "abc%2Fdef",
            "https://example.com",
        ] {
            assert!(endpoint(&update(bad)).is_err());
        }
        assert!(endpoint(&SheetRequest::Available).is_err());
    }
}
