//! Settings > You and the Agent, laid out as the reference app's: the model key first, then one
//! card of the models each job uses, the two decision models, the runs and the agent panel. The
//! page is drawn whole here and kept up to date in place by `agent.js`.

use crate::{
    agent_settings::{KeyProvider, PlanStatus},
    locale::t,
    pages::agent::{AgentView, plan_detail},
};

use super::{
    PageSnapshot,
    controls::{description, phrase},
    esc,
    icons::icon,
};

/// Where the search's index of the rows takes the key's status from, as a page is drawn.
pub(super) const KEY_STATUS: &str = "<!--sid-key-status-->";

const MACHINE: &str = if cfg!(target_os = "macos") {
    "Mac"
} else {
    "computer"
};

pub(super) fn agent(snap: &PageSnapshot) -> String {
    match &snap.agent {
        Some(view) => page(view, &esc(&view.key_status())),
        None => page(&AgentView::default(), KEY_STATUS),
    }
}

fn page(view: &AgentView, status: &str) -> String {
    let settings = &view.settings;
    let state = view.json().to_string().replace('<', "\\u003c");
    let mut rows = vec![
        model_row(
            "driving",
            "Model that drives the page",
            "Any model OpenRouter lists. The checks between its batches use the runner's own decision model.",
            settings.driving_model(),
            "",
            None,
            view.running,
        ),
        model_row(
            "planning",
            "Model that plans",
            "Writes the plan before each run (where it starts, when it is done, its milestones), the chat's answers and the plan of a web search. Every run waits for it before it starts, so a fast model is best. Unset, the driving model does it.",
            &settings.planning,
            "The driving model",
            Some("Use the driving model"),
            false,
        ),
        model_row(
            "quick",
            "Quick answers",
            "Answers in words that need no page: a conversation, a short look at your mail or calendar. Unset, as before.",
            &settings.quick,
            "As before",
            Some("Unset"),
            false,
        ),
        model_row(
            "deep",
            "Deep answers",
            "Answers that need careful thought: a comparison, a plan, a long piece of writing, a careful reading of several messages. The chat's Auto lets the router choose between quick and deep at no extra call.",
            &settings.deep,
            "As before",
            Some("Unset"),
            false,
        ),
        model_row(
            "image",
            "Pictures",
            "Draws a picture you ask for (\u{201c}draw a cat\u{201d}), saved in Downloads and shown in the chat. Choose a model whose output includes images; with an OpenAI key or your own server, an images model such as gpt-image-1. Unset, no picture is drawn.",
            &settings.image,
            "None",
            Some("Unset"),
            false,
        ),
        model_row(
            "summary",
            "Summaries",
            "Writes the summary of a long run's history when it is folded. Unset, the driving model.",
            &settings.summary,
            "The driving model",
            Some("Unset"),
            false,
        ),
        text_row(
            "decider",
            "Checks",
            "The decision model that checks the screen and routes each request: a model of the Decisions API. Empty, the runner's default.",
            &settings.decider,
            "~typesafe/jev-latest",
        ),
        text_row(
            "local_server",
            "Model server",
            "An OpenAI-compatible server of your own, such as Ollama (http://localhost:11434/v1) or LM Studio. Set, every model call goes there, with the models named above, and nothing goes to OpenRouter or OpenAI. A key, if it needs one, comes from SID_LOCAL_MODEL_KEY.",
            &settings.local_server,
            "http://localhost:11434/v1",
        ),
        text_row(
            "search",
            "Web search",
            "The model that searches the web for a fact, through OpenRouter. Empty, Perplexity's Sonar.",
            &settings.search,
            "perplexity/sonar",
        ),
        row(
            "Runs",
            "Each run's task, steps and pictures are kept in the runs folder.",
            &format!(
                r#"<button type="button" class="button" data-reveal="runs">{}</button>"#,
                esc(t("Open Folder"))
            ),
        ),
    ];
    if !view.incognito {
        rows.push(row(
            "Show the agent panel",
            if cfg!(target_os = "macos") {
                "Beside the page in this window (⌘K)."
            } else {
                "Beside the page in this window (Ctrl+K)."
            },
            &format!(
                r#"<button type="button" class="switch" role="switch" aria-checked="{}" aria-label="{}" data-panel></button>"#,
                view.show_panel,
                esc(t("Show the agent panel"))
            ),
        ));
    }
    format!(
        r#"<div class="agent-settings" data-agent data-machine="{machine}"><div hidden><!--sid-form-token--></div><script type="application/json" id="agent-state">{state}</script><p class="feedback error" data-agent-failure role="status" hidden></p>{key}{plans}<div class="card">{rows}</div></div>"#,
        key = key_card(view, status),
        plans = plan_card(view),
        rows = rows.concat(),
        machine = t(MACHINE),
    )
}

/// The model key: which one is in use, and a field to check and keep another.
fn key_card(view: &AgentView, status: &str) -> String {
    let provider = view.in_use.unwrap_or(KeyProvider::OpenRouter);
    let title = provider.title();
    let reveal = t(if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in folder"
    });
    let providers: String = KeyProvider::ALL
        .into_iter()
        .map(|choice| {
            format!(
                r#"<button type="button" data-provider="{}" aria-pressed="{}">{}</button>"#,
                choice.key(),
                choice == provider,
                choice.title()
            )
        })
        .collect();
    let placeholder = if view.keeps(provider) {
        phrase("Paste a new {} key to replace it", &[&title])
    } else {
        phrase("Paste your {} key", &[&title])
    };
    let machine = t(MACHINE);
    let remove_label = phrase("Remove the {} key", &[&title]);
    let foot = phrase(
        "The key is checked with {} once, then kept in Sid's .env file on this {}, where the agent reads it. Nothing goes to a server of Sid's.",
        &[&title, &machine],
    );
    format!(
        r#"<div class="card key-card"><div class="row"><div class="texts"><strong>{model_key}</strong><span class="detail" data-key-detail>{status}</span></div><div class="control"><span class="key-mark" data-key-mark data-kept="{kept}">{warning}{check}</span><button type="button" class="button" data-reveal="env">{reveal}</button></div></div><div class="key-body" data-row-divider><div class="key-header"><div class="segment" role="group" aria-label="{provider_label}">{providers}</div><button type="button" class="link-button" data-remove-key {remove}>{remove_label}</button></div><form class="key-entry" data-key-form><input type="password" class="field" data-key aria-label="{model_key}" placeholder="{placeholder}" maxlength="512" autocomplete="off" spellcheck="false"><button type="submit" class="button primary" data-keep disabled>{keep}</button></form><p class="key-outcome" data-outcome role="status" hidden></p><div class="key-foot"><p data-key-foot>{foot}</p><a class="link-button" data-keys-page href="{page}" target="_blank" rel="noopener">{keys_label}</a></div></div></div>"#,
        kept = !view.kept.is_empty(),
        warning = icon("warning-fill", 16, 2.0),
        check = icon("check-circle-fill", 16, 2.0),
        remove = if view.keeps(provider) { "" } else { "hidden" },
        placeholder = esc(placeholder.plain()),
        page = provider.keys_page(),
        model_key = t("Model key"),
        provider_label = t("Model provider"),
        remove_label = remove_label.plain(),
        keep = t("Check and Keep"),
        foot = foot.plain(),
        keys_label = t("Where keys come from"),
    )
}

/// The plans: a Claude or ChatGPT plan the person already pays for, used through its own program
/// on this computer. The page's script keeps each row up to date (`drawPlans`).
fn plan_card(view: &AgentView) -> String {
    let chosen = view.subscription.filter(|_| !view.server);
    let rows: String = view
        .plans
        .iter()
        .map(|(plan, status)| {
            let using = chosen == Some(*plan);
            let ready = matches!(status, PlanStatus::Ready(_));
            format!(
                r#"<div class="row" data-plan="{key}"><div class="texts"><strong>{title}</strong><span class="detail" data-plan-detail>{detail}</span></div><div class="control"><button type="button" class="button" data-plan-stop {stop_hidden}>{stop}</button><button type="button" class="button primary" data-plan-use {use_hidden} {use_disabled}>{use_label}</button></div></div>"#,
                key = plan.key(),
                title = plan.title(),
                detail = esc(&plan_detail(*plan, status)),
                stop = esc(t("Stop using this plan")),
                use_label = esc(t("Use this plan")),
                stop_hidden = if using { "" } else { "hidden" },
                use_hidden = if using { "hidden" } else { "" },
                use_disabled = if ready { "" } else { "disabled" },
            )
        })
        .collect();
    let again = format!(
        r#"<button type="button" class="button" data-plan-check>{}</button>"#,
        esc(t("Check again"))
    );
    format!(
        r#"<div class="card plan-card">{head}{rows}<div class="row"><div class="texts"><span class="detail">{note}</span></div></div><div class="row" data-plan-server {server_hidden}><div class="texts"><span class="detail">{server}</span></div></div></div>"#,
        head = row(
            "Claude or ChatGPT plan",
            "Use a plan you already pay for, through its own program on this computer: Claude Code or Codex. Sid starts that program for each model call, so your sign-in stays with it and Sid never sees it.",
            &again,
        ),
        note = esc(t(
            "Claude runs the Claude model chosen below, or Sonnet when none is. ChatGPT runs the model Codex is set to, unless an OpenAI model is chosen below. Web search, pictures and the stronger model for a stuck step need an OpenRouter or OpenAI key, and the checks of the screen use the key when one is kept. Your plan's own limits and terms apply, as when you use its program yourself."
        )),
        server = esc(t(
            "A model server of your own is set, so it takes every call and the plan is not used."
        )),
        server_hidden = if view.server { "" } else { "hidden" },
    )
}

fn row(title: &'static str, detail: &'static str, control: &str) -> String {
    format!(
        r#"<div class="row">{}<div class="control">{control}</div></div>"#,
        description(title, detail)
    )
}

/// A job's model: the one chosen, or what the job falls back to, and a way back to that.
fn model_row(
    role: &str,
    title: &'static str,
    detail: &'static str,
    value: &str,
    fallback: &'static str,
    unset: Option<&'static str>,
    disabled: bool,
) -> String {
    let value = value.trim();
    let fallback = t(fallback);
    let pill = unset.map_or_else(String::new, |label| {
        format!(
            r#"<button type="button" class="button" data-unset="{role}" {}>{}</button>"#,
            if value.is_empty() { "hidden" } else { "" },
            esc(t(label))
        )
    });
    format!(
        r#"<div class="row popup-row">{texts}<div class="control">{pill}<button type="button" class="popup-face{unset_class}" data-model="{role}" data-fallback="{fallback}" aria-label="{label}" aria-haspopup="dialog" aria-expanded="false" {disabled}><span class="popup-title">{shown}</span>{chevron}</button></div></div>"#,
        texts = description(title, detail),
        unset_class = if value.is_empty() { " unset" } else { "" },
        fallback = esc(fallback),
        label = esc(t(title)),
        disabled = if disabled { "disabled" } else { "" },
        shown = esc(if value.is_empty() { fallback } else { value }),
        chevron = icon("chevron-down", 15, 2.4),
    )
}

fn text_row(
    field: &str,
    title: &'static str,
    detail: &'static str,
    value: &str,
    placeholder: &str,
) -> String {
    row(
        title,
        detail,
        &format!(
            r#"<input class="field agent-field" data-text="{field}" aria-label="{}" value="{}" placeholder="{}" maxlength="200" autocomplete="off" spellcheck="false">"#,
            esc(t(title)),
            esc(value),
            esc(placeholder),
        ),
    )
}

/// What floats over the page: the model list, and the question before a key is removed.
pub(super) fn overlays() -> String {
    let icons: String = [
        ("text", "textformat", 15, 1.6),
        ("image", "photo", 15, 1.6),
        ("file", "doc", 15, 1.6),
        ("audio", "waveform", 15, 1.6),
        ("video", "film", 15, 1.6),
        ("keyboard", "keyboard", 24, 1.25),
        ("warning", "warning", 15, 1.6),
    ]
    .into_iter()
    .map(|(kind, name, size, weight)| {
        format!(
            r#"<span data-icon="{kind}">{}</span>"#,
            icon(name, size, weight)
        )
    })
    .collect();
    let keys_pages: String = KeyProvider::ALL
        .into_iter()
        .map(|provider| {
            format!(
                r#"<span data-provider-info="{}" data-title="{}" data-keys="{}"></span>"#,
                provider.key(),
                provider.title(),
                provider.keys_page()
            )
        })
        .collect();
    format!(
        r#"<div class="picker" id="model-picker" role="dialog" aria-label="{choose}" hidden><i class="picker-arrow" aria-hidden="true"></i><div class="picker-search">{search}<input type="text" data-picker-query aria-label="{search_models}" autocomplete="off" spellcheck="false"><span class="spinner" data-picker-spinner aria-label="{loading}" hidden></span><button type="button" class="picker-refresh" data-picker-refresh aria-label="{refetch}" title="{refetch}">{refresh}</button></div><div class="picker-tools"><label class="check" title="{images_tip}"><input type="checkbox" data-picker-images><span class="box">{tick}</span><span>{only_images}</span></label><span class="shown" data-picker-count></span></div><p class="picker-failure" data-picker-failure hidden></p><div class="picker-line"></div><div class="picker-list" role="listbox" aria-label="{models}" data-picker-list></div><div class="picker-line"></div><div class="picker-effort" data-picker-effort hidden></div><div class="picker-detail" data-picker-detail></div></div>
<div class="alert-veil" data-alert hidden><div class="alert" role="alertdialog" aria-modal="true" aria-labelledby="alert-title" aria-describedby="alert-message"><span class="alert-badge" aria-hidden="true">{mark}</span><h2 id="alert-title" data-alert-title></h2><p id="alert-message" data-alert-message></p><div class="alert-actions"><button type="button" class="button" data-alert-cancel>{cancel}</button><button type="button" class="button primary" data-alert-remove>{remove}</button></div></div></div><template id="agent-icons">{icons}{keys_pages}</template>"#,
        search = icon("search", 17, 1.7),
        refresh = icon("refresh", 18, 1.35),
        tick = icon("check", 10, 4.0),
        mark = icon("alert-mark", 24, 1.0),
        choose = esc(t("Choose a model")),
        search_models = esc(t("Search models")),
        loading = esc(t("Loading")),
        refetch = esc(t("Fetch the list from OpenRouter again")),
        images_tip = esc(t(
            "The agent sends a screenshot every step, so the driving model has to read images."
        )),
        only_images = esc(t("Only models that read images")),
        models = esc(t("Models")),
        cancel = esc(t("Cancel")),
        remove = esc(t("Remove")),
    )
}
