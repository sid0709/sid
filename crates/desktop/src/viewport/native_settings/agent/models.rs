//! You and the Agent's models: the model each job uses, chosen in a picker of the models
//! OpenRouter lists (searched as it is typed, narrowed to those that read images), with the way
//! back to what the job falls back to; the checks, the model server and web search as typed; the
//! runs' folder; and the agent panel.

use design_tokens::menu;
use design_ui::{Choice, Value};
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, prelude::*, px};

use super::{
    super::{
        Look,
        choices::chips,
        forms::sheet as sheet_over,
        parts::{button, link_pill, plain, row, switch},
        wire::{close_sheet, form_field, form_row, turned},
    },
    agent_change,
    model_rows::{filter_bar, model_row, nothing_found},
};
use crate::{
    agent_settings::AgentHub,
    locale::t,
    pages::AgentView,
    window::{BrowserWindow, SettingsForm},
};

/// The picker of the model of the job named after this.
const PICKER: &str = "agent-model:";
/// The search over the picker's list, typed in a form of its own that is never sent.
const SEARCH: &str = "agent-model-search";
/// The most models the picker lists at once; a search narrows them.
const MOST: usize = 150;

/// Each job's model: its role, title, what it is for, what it falls back to, and the words of the
/// way back to that (none for the driving model, which has no fallback).
const ROLES: [(&str, &str, &str, &str, Option<&str>); 7] = [
    (
        "driving",
        "Model that drives the page",
        "Any model OpenRouter lists. The checks between its batches use the runner's own decision model.",
        "",
        None,
    ),
    (
        "captcha",
        "CAPTCHA reader",
        "Reads a CAPTCHA picture when the agent solves a human check in Auto mode: the characters of an image, or what its pictures show. The driving model still ticks, types and clicks. Choose a model that reads images. Unset, Gemini 4 Neon reads it.",
        "Gemini 4 Neon",
        Some("Use Gemini 4 Neon"),
    ),
    (
        "planning",
        "Model that plans",
        "Writes the plan before each run (where it starts, when it is done, its milestones), the chat's answers and the plan of a web search. Every run waits for it before it starts, so a fast model is best. Unset, the driving model does it.",
        "The driving model",
        Some("Use the driving model"),
    ),
    (
        "quick",
        "Quick answers",
        "Answers in words that need no page: a conversation, a short look at your mail or calendar. Unset, as before.",
        "As before",
        Some("Unset"),
    ),
    (
        "deep",
        "Deep answers",
        "Answers that need careful thought: a comparison, a plan, a long piece of writing, a careful reading of several messages. The chat's Auto lets the router choose between quick and deep at no extra call.",
        "As before",
        Some("Unset"),
    ),
    (
        "image",
        "Pictures",
        "Draws a picture you ask for (\u{201c}draw a cat\u{201d}), saved in Downloads and shown in the chat. Choose a model whose output includes images; with an OpenAI key or your own server, an images model such as gpt-image-1. Unset, no picture is drawn.",
        "None",
        Some("Unset"),
    ),
    (
        "summary",
        "Summaries",
        "Writes the summary of a long run's history when it is folded. Unset, the driving model.",
        "The driving model",
        Some("Unset"),
    ),
];

/// The model `role` uses now, as the settings name it.
fn model_of(view: &AgentView, role: &str) -> String {
    let settings = &view.settings;
    match role {
        "driving" => settings.driving_model().to_owned(),
        "captcha" => settings.captcha.clone(),
        "planning" => settings.planning.clone(),
        "quick" => settings.quick.clone(),
        "deep" => settings.deep.clone(),
        "image" => settings.image.clone(),
        _ => settings.summary.clone(),
    }
}

/// The card of the models, the typed settings, the runs and the panel.
pub(super) fn card(view: &AgentView, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = Vec::new();
    for (index, (role, title, detail, fallback, unset)) in ROLES.into_iter().enumerate() {
        let value = model_of(view, role);
        let value = value.trim();
        let mut controls = Vec::new();
        if let Some(label) = unset.filter(|_| !value.is_empty()) {
            controls.push(
                button(
                    tk,
                    medium,
                    ("agent-model-unset", index),
                    t(label),
                    agent_change(
                        cx,
                        "model",
                        vec![("role", role.into()), ("value", "".into())],
                    ),
                )
                .into_any_element(),
            );
        }
        let shown: SharedString = if value.is_empty() {
            t(fallback).into()
        } else {
            value.to_owned().into()
        };
        let held = (role == "driving" || role == "captcha") && view.running;
        let open = cx.listener(move |view, _: &ClickEvent, window, cx| {
            view.change_agent("catalog", &[("action", "open")], window, cx);
            view.open_settings_sheet(format!("{PICKER}{role}").into(), cx);
        });
        if held {
            controls.push(Value::new(plain(tk), shown).into_any_element());
        } else {
            controls
                .push(link_pill(tk, ("agent-model", index), Some(shown), open).into_any_element());
        }
        rows.push(row(tk, medium, t(title), Some(t(detail).into()), controls));
        // A plan's program has efforts of its own, chosen in the model's picker, and what a server of their own takes is
        // not known: the switch is a key's.
        if role == "driving" && view.subscription.is_none() && !view.server {
            let on = view.settings.thinking;
            let press = agent_change(cx, "thinking", vec![("value", turned(on).into())]);
            rows.push(row(
                tk,
                medium,
                t("Think before each step"),
                Some(t("The driving model thinks before it answers. Better at hard tasks, but slower at every step and costs more. Off, it answers at once.").into()),
                vec![switch(tk, "agent-thinking", on, press).into_any_element()],
            ));
        }
    }
    for (field, title, detail, placeholder, value) in [
        (
            "decider",
            "Checks",
            "The decision model that checks the screen and routes each request: a model of the Decisions API. Empty, the runner's default.",
            "~typesafe/jev-latest",
            &view.settings.decider,
        ),
        (
            "local_server",
            "Model server",
            "An OpenAI-compatible server of your own, such as Ollama (http://localhost:11434/v1) or LM Studio. Set, every model call goes there, with the models named above, and nothing goes to OpenRouter or OpenAI. A key, if it needs one, comes from SID_LOCAL_MODEL_KEY.",
            "http://localhost:11434/v1",
            &view.settings.local_server,
        ),
        (
            "search",
            "Web search",
            "The model that searches the web for a fact, through OpenRouter. Empty, Perplexity's Sonar.",
            "perplexity/sonar",
            &view.settings.search,
        ),
    ] {
        let form = SettingsForm {
            id: SharedString::from(format!("agent-text-{field}")),
            key: "agent/text",
            fixed: vec![("field", field.into())],
            fields: vec![("value", value.clone().into())],
        };
        rows.push(form_row(
            look,
            cx,
            (title, Some(t(detail).into())),
            &form,
            &[("value", placeholder, px(220.))],
            "Save",
        ));
    }
    rows.push(row(
        tk,
        medium,
        t("Runs"),
        Some(t("Each run's task, steps and pictures are kept in the runs folder.").into()),
        vec![
            button(
                tk,
                medium,
                "agent-open-runs",
                t("Open Folder"),
                agent_change(cx, "reveal", vec![("target", "runs".into())]),
            )
            .into_any_element(),
        ],
    ));
    if !view.incognito {
        let detail = if cfg!(target_os = "macos") {
            "Beside the page in this window (⌘K)."
        } else {
            "Beside the page in this window (Ctrl+K)."
        };
        let shown = view.show_panel;
        let press = agent_change(
            cx,
            "panel",
            vec![("value", if shown { "off" } else { "on" }.into())],
        );
        rows.push(row(
            tk,
            medium,
            t("Show the agent panel"),
            Some(t(detail).into()),
            vec![switch(tk, "agent-panel", shown, press).into_any_element()],
        ));
    }
    super::super::parts::card(tk, rows).into_any_element()
}

/// The picker of a job's model, when it is the sheet open: the search, the models that read
/// images only, the list, and with a plan the efforts its program takes.
pub(super) fn sheet(
    open: &SharedString,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let role = open.strip_prefix(PICKER)?;
    let (_, title, ..) = ROLES.into_iter().find(|(name, ..)| *name == role)?;
    let role: &'static str = ROLES.into_iter().find(|(name, ..)| *name == role)?.0;
    let (tk, medium) = (look.tk, look.medium);
    let hub = cx.global::<AgentHub>().clone();
    let catalog = hub.catalog();
    let fields = &look.browser.settings_fields;
    let typed = fields
        .field(SEARCH, "q")
        .map(|field| field.read(cx).text().trim().to_lowercase())
        .unwrap_or_default();
    let images = fields
        .pick(SEARCH, "images")
        .map_or(role == "driving" || role == "captcha", |value| value.as_ref() == "on");
    let words: Vec<&str> = typed.split_whitespace().collect();
    let current = model_of(&look.browser.agent_view(), role);
    let search = SettingsForm {
        id: SEARCH.into(),
        key: SEARCH,
        fixed: Vec::new(),
        fields: vec![("q", SharedString::default())],
    };
    let toggle = Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
        view.pick_settings_value(
            SEARCH.into(),
            "images",
            if images { "off" } else { "on" }.into(),
            cx,
        );
    }));
    let refresh = Box::new(agent_change(
        cx,
        "catalog",
        vec![("action", "refresh".into())],
    ));
    let found: Vec<_> = catalog
        .models
        .iter()
        .filter(|model| {
            (!images || model.sees_images()) && (words.is_empty() || model.matches(&words))
        })
        .collect();
    let mut body = vec![
        form_field(look, cx, &search, ("q", t("Search models"), px(384.))),
        filter_bar(tk, images, (found.len(), catalog.loading), toggle, refresh),
    ];
    if let Some(failure) = catalog.failure.as_ref() {
        body.push(design_ui::Notice::new(plain(tk), failure.clone(), true).into_any_element());
    }
    let models = found
        .into_iter()
        .take(MOST)
        .enumerate()
        .map(|(index, model)| {
            let id = model.id.clone();
            let pick = Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
                if view.change_agent("model", &[("role", role), ("value", &id)], window, cx) {
                    view.close_settings_sheet(window, cx);
                }
            }));
            model_row(
                tk,
                medium,
                ("agent-model-choice", index),
                model,
                model.id == current,
                pick,
            )
        })
        .collect::<Vec<_>>();
    let list = if models.is_empty() && !catalog.loading {
        vec![nothing_found(tk)]
    } else {
        models
    };
    body.push(
        div()
            .id("agent-model-list")
            .max_h(menu::LIST_MAX_HEIGHT)
            .overflow_y_scroll()
            .mx(px(-6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(list)
            .into_any_element(),
    );
    if let Some(plan) = hub.plan() {
        let effort = look.browser.agent_view().settings.effort.clone();
        let efforts = plan
            .efforts()
            .iter()
            .map(|&value| Choice {
                label: value.into(),
                chosen: value == effort,
                press: agent_change(cx, "effort", vec![("value", value.into())]),
            })
            .collect();
        body.push(chips(tk, medium, "agent-effort".into(), efforts, false).into_any_element());
    }
    let actions =
        vec![button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element()];
    // The driving model is sent a screenshot every step: its sheet says why the filter is on.
    let line = (role == "driving").then(|| {
        t("The agent sends a screenshot every step, so the driving model has to read images.")
            .into()
    });
    Some(sheet_over(tk, (t(title).into(), line), body, actions).into_any_element())
}
