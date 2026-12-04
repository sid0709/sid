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
    let placeholder = if status.file_key || status.environment_key {
        format!("Paste a new {} key to replace it", provider.name())
    } else {
        format!("Paste your {} API key", provider.name())
    };
    let key_page = match provider {
        crate::sidebar::settings::Provider::OpenRouter => "https://openrouter.ai/settings/keys",
        crate::sidebar::settings::Provider::OpenAi => "https://platform.openai.com/api-keys",
    };
    let action = action("agent-credentials-save", "agent");
    let field = format!(
        r#"<form class="key-entry" action="{action}" method="post"><!--sid-form-token-->{}<input type="password" class="field" name="value" aria-label="API key" maxlength="512" required autocomplete="off" placeholder="{}"><button class="button primary">Check and Keep</button></form>"#,
        hidden("provider", provider.key()),
        super::esc(&placeholder),
    );
    let remove = if status.file_key {
        confirm(
            "agent-credentials-remove",
            provider.key(),
            "agent",
            &format!("Remove the {} key", provider.name()),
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
        &submit(
            "agent-config",
            "open",
            "agent",
            if cfg!(target_os = "macos") {
                "Show in Finder"
            } else {
                "Show in folder"
            },
        ),
    );
    card(&format!(
        r#"{title}<div class="key-body" data-row-divider><div class="key-header">{choices}{remove}</div>{field}<div class="key-foot"><p>Sid checks your key with the selected provider and keeps it in agent.toml on this computer.</p><a href="{key_page}" target="_blank" rel="noopener">Where keys come from</a></div></div>"#
    ))
}
