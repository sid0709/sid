use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return String::new();
    }
    let status = snap.agent_credentials;
    let provider = status.provider;
    let detail = if status.environment_key {
        format!(
            "Sid uses the {} key from your environment.",
            provider.name()
        )
    } else if status.file_key {
        format!("Sid uses the {} key saved in agent.toml.", provider.name())
    } else {
        format!("Add an API key to run the agent with {}.", provider.name())
    };
    let action = action("agent-credentials-save", "agent");
    let field = format!(
        r#"<form class="key-entry" action="{action}" method="post"><!--sid-form-token-->{}<input type="password" class="field" name="value" aria-label="API key" maxlength="512" required autocomplete="off" placeholder="Paste your {} API key"><button class="button">Save</button></form>"#,
        hidden("provider", provider.key()),
        provider.name(),
    );
    let remove = if status.file_key {
        confirm(
            "agent-credentials-remove",
            provider.key(),
            "agent",
            "Remove key",
            "Remove the saved key from agent.toml?",
        )
    } else {
        String::new()
    };
    let choices = segment(
        "agent-credentials-provider",
        "agent",
        "Model provider",
        &[("openrouter", "OpenRouter"), ("openai", "OpenAI")],
        provider.key(),
        false,
    );
    let title = row(
        "Model key",
        &detail,
        &submit("agent-config", "open", "agent", "Show in folder"),
    );
    card(&format!(
        r#"{title}<div class="key-body" data-row-divider><div class="key-header">{choices}{remove}</div>{field}<p>The key is kept in agent.toml on this computer. Sid uses it to connect to your provider.</p></div>"#
    ))
}
