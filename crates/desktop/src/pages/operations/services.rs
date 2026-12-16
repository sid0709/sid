use serde_json::Value;

use crate::services::{Action, mcp};

use super::Field;

pub(super) fn action(action: &str, field: Field<'_>) -> Option<Action> {
    let id = || {
        let id = field("id");
        (id.len() == 22
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
        .then(|| id.to_owned())
    };
    match action {
        "service-google" => {
            let gmail = field("gmail") == "on";
            let calendar = field("calendar") == "on";
            let sheets = field("sheets") == "on";
            (gmail || calendar || sheets).then_some(Action::ConnectGoogle {
                gmail,
                calendar,
                sheets,
            })
        }
        "service-google-cancel" => Some(Action::CancelGoogle),
        "service-google-data" if matches!(field("value"), "gmail" | "calendar") => {
            Some(Action::GoogleData {
                id: id()?,
                service: field("value").into(),
            })
        }
        "service-google-remove" => Some(Action::DisconnectGoogle(id()?)),
        "service-mcp-add" => Some(Action::SaveMcp(mcp::Server::new(
            field("name"),
            field("target"),
            field("transport"),
            field("arguments"),
            field("token"),
        )?)),
        "service-mcp-refresh" => Some(Action::RefreshMcp(id()?)),
        "service-mcp-enable" => Some(Action::SetMcpEnabled {
            id: id()?,
            enabled: super::toggle(field("value"))?,
        }),
        "service-mcp-remove" => Some(Action::RemoveMcp(id()?)),
        "service-mcp-call" => {
            let id = id()?;
            let tool = field("tool");
            let args = field("arguments").trim();
            if !mcp::valid_tool(tool) || args.len() > 4096 {
                return None;
            }
            let arguments = if args.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str::<Value>(args).ok()?
            };
            arguments.is_object().then(|| Action::CallMcp {
                id,
                tool: tool.into(),
                arguments,
            })
        }
        _ => None,
    }
}
