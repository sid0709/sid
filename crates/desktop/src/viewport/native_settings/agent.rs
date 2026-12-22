//! Settings > You and the Agent in GPUI: the switch of every AI feature and what each is set to,
//! the model key (checked and kept, or removed behind a question), a Claude or ChatGPT plan, the
//! models each job uses with their picker (`agent/models.rs`), the scheduled tasks and reminders
//! (`agent/schedules.rs`) and the recorded routines (`agent/routines.rs`). The agent's own
//! changes go through `Pages::change_agent`.

mod credit;
mod model_rows;
mod models;
mod routines;
mod schedules;

use design_ui::{Notice, Value, icon};
use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*, px};

use super::{
    Look,
    choices::chips,
    parts::{Press, button, card, group, link_row, plain, row},
    wire::{close_sheet, form_field, go, open_sheet, send_form, switch_row},
};
use crate::{
    agent_settings::{KeyProvider, PlanStatus},
    locale::{phrase, t},
    pages::{AgentView, PageSnapshot, plan_detail},
    window::{BrowserWindow, SettingsForm},
};

/// The question before the key of the provider named after this is removed.
const REMOVE_KEY: &str = "agent-key-remove:";
/// The form of a key typed to keep.
const KEY_FORM: &str = "agent-key";

/// A change of the agent's settings, as its page posts `name` with `fields`.
pub(super) fn agent_change(
    cx: &Context<BrowserWindow>,
    name: &'static str,
    fields: Vec<(&'static str, SharedString)>,
) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        let sent: Vec<(&str, &str)> = fields
            .iter()
            .map(|(field, value)| (*field, value.as_ref()))
            .collect();
        view.change_agent(name, &sent, window, cx);
    }))
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let view = look.browser.agent_view();
    let mut groups = Vec::new();
    groups.extend(ai_features(snap, &view, look, cx));
    groups.push(key_card(&view, look, cx));
    groups.push(plans_card(&view, look, cx));
    groups.push(models::card(&view, look, cx));
    groups.extend(schedules::render(snap, look, cx));
    groups.extend(routines::render(snap, look, cx));
    groups
}

/// The switch of every AI feature, and what each is set to now.
fn ai_features(
    snap: &PageSnapshot,
    view: &AgentView,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let on = !snap.preferences.ai_off;
    let detail = if on {
        "The agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar. Off, none of them shows and no model is called."
    } else {
        "Off: the agent panel, the Full Agent, Lasso, Group Tabs with AI and Ask in the address bar are hidden, and no model is called."
    };
    let mut rows = vec![switch_row(
        look,
        cx,
        "ai-features",
        ("Use AI features", Some(t(detail).into())),
        on,
    )];
    let state = |enabled: bool| if on && enabled { "On" } else { "Off" };
    let lasso = &snap.preferences.lasso;
    let permission = if on {
        view.settings.permission()
    } else {
        "Nothing"
    };
    let key = if view.in_use.is_some() {
        "Set"
    } else {
        "Not set"
    };
    for (name, value) in [
        ("Agent panel and Full Agent", state(true)),
        ("Lasso on selected text", state(lasso.selection)),
        ("Lasso on an area of the page", state(lasso.area)),
        ("Group Tabs with AI", state(true)),
        ("Ask in the address bar", state(true)),
        ("What the agent may do", permission),
        ("Provider key", key),
    ] {
        // "Set" here says a key is kept; on the shortcut button it is the verb.
        let said = if value == "Set" {
            crate::locale::t_in("status", value)
        } else {
            t(value)
        };
        rows.push(row(
            tk,
            medium,
            t(name),
            None,
            vec![Value::new(plain(tk), said).into_any_element()],
        ));
    }
    Some(
        group(
            tk,
            t("AI features"),
            t("The agent's permission is chosen in the agent panel or under the Full Agent's composer: Read only, Step by step, Ask first or Auto. Payments and deletions are asked about every time in Ask first, and every important step in Step by step."),
            card(tk, rows),
        )
        .into_any_element(),
    )
}

/// The word for this computer.
fn machine() -> &'static str {
    t(if cfg!(target_os = "macos") {
        "Mac"
    } else {
        "computer"
    })
}

/// The model key: which is in use, the provider a new one is for, the field to check and keep it,
/// what the last check came to, and where keys come from.
fn key_card(view: &AgentView, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let chosen = look
        .browser
        .settings_fields
        .pick(KEY_FORM, "provider")
        .and_then(|key| KeyProvider::from_key(key))
        .or(view.in_use)
        .unwrap_or(KeyProvider::OpenRouter);
    let title = chosen.title();
    let reveal = t(if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in folder"
    });
    let mut head = Vec::new();
    if !view.kept.is_empty() {
        head.push(icon("settings/check-circle-fill", px(16.), tk.success).into_any_element());
    }
    head.push(
        button(
            tk,
            medium,
            "agent-reveal-env",
            reveal,
            agent_change(cx, "reveal", vec![("target", "env".into())]),
        )
        .into_any_element(),
    );
    let providers = KeyProvider::ALL
        .into_iter()
        .map(|provider| design_ui::Choice {
            label: provider.title().into(),
            chosen: provider == chosen,
            press: {
                let key = provider.key();
                Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    view.pick_settings_value(KEY_FORM.into(), "provider", key.into(), cx);
                }))
            },
        })
        .collect();
    let mut provider_controls =
        vec![chips(tk, medium, "agent-provider".into(), providers, false).into_any_element()];
    if view.keeps(chosen) {
        provider_controls.push(
            button(
                tk,
                medium,
                "agent-remove-key",
                phrase("Remove the {} key", &[&title]),
                open_sheet(cx, format!("{REMOVE_KEY}{}", chosen.key())),
            )
            .into_any_element(),
        );
    }
    let form = SettingsForm {
        id: KEY_FORM.into(),
        key: "agent/key-keep",
        fixed: vec![("provider", chosen.key().into())],
        fields: vec![("value", SharedString::default())],
    };
    let entry = vec![
        form_field(look, cx, &form, ("value", t("Model key"), px(300.))),
        design_ui::Button::new(plain(tk), "agent-keep-key", t("Check and Keep"))
            .primary()
            .on_click(send_form(cx, &form))
            .into_any_element(),
    ];
    let mut rows = vec![
        row(
            tk,
            medium,
            t("Model key"),
            Some(view.key_status().into()),
            head,
        ),
        row(tk, medium, t("Model provider"), None, provider_controls),
        row(tk, medium, SharedString::default(), None, entry),
    ];
    if let Some(result) = view.key_result.as_ref() {
        rows.push(Notice::new(plain(tk), result.message.clone(), !result.ok).into_any_element());
    }
    if view.keeps(KeyProvider::OpenRouter) {
        rows.extend(credit::rows(view, look, cx));
    }
    let foot = phrase(
        "The key is checked with {} once, then kept in Sid's .env file on this {}, where the agent reads it. Nothing goes to a server of Sid's.",
        &[&title, &machine()],
    );
    rows.push(link_row(
        tk,
        medium,
        "agent-keys-page",
        (t("Where keys come from").into(), Some(foot.into())),
        None,
        go(cx, chosen.keys_page()),
    ));
    card(tk, rows).into_any_element()
}

/// A Claude or ChatGPT plan already paid for, used through its own program on this computer.
fn plans_card(view: &AgentView, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let chosen = view.subscription.filter(|_| !view.server);
    let again = button(
        tk,
        medium,
        "agent-plans-check",
        t("Check again"),
        agent_change(cx, "plans", vec![("action", "refresh".into())]),
    );
    let mut rows = vec![row(
        tk,
        medium,
        t("Claude or ChatGPT plan"),
        Some(t("Use a plan you already pay for, through its own program on this computer: Claude Code or Codex. Sid starts that program for each model call, so your sign-in stays with it and Sid never sees it.").into()),
        vec![again.into_any_element()],
    )];
    for (index, (plan, status)) in view.plans.iter().enumerate() {
        let using = chosen == Some(*plan);
        let control = if using {
            button(
                tk,
                medium,
                ("agent-plan-stop", index),
                t("Stop using this plan"),
                agent_change(cx, "subscription", vec![("value", "".into())]),
            )
        } else {
            design_ui::Button::new(plain(tk), ("agent-plan-use", index), t("Use this plan"))
                .primary()
                .disabled(!matches!(status, PlanStatus::Ready(_)))
                .on_click(agent_change(
                    cx,
                    "subscription",
                    vec![("value", plan.key().into())],
                ))
        };
        rows.push(row(
            tk,
            medium,
            plan.title(),
            Some(plan_detail(*plan, status).into()),
            vec![control.into_any_element()],
        ));
    }
    rows.push(row(
        tk,
        medium,
        SharedString::default(),
        Some(t("Claude runs the Claude model chosen below, or Sonnet when none is. ChatGPT runs the model Codex is set to, unless an OpenAI model is chosen below. Web search, pictures and the stronger model for a stuck step need an OpenRouter or OpenAI key, and the checks of the screen use the key when one is kept. Your plan's own limits and terms apply, as when you use its program yourself.").into()),
        Vec::new(),
    ));
    if view.server {
        rows.push(row(
            tk,
            medium,
            SharedString::default(),
            Some(t("A model server of your own is set, so it takes every call and the plan is not used.").into()),
            Vec::new(),
        ));
    }
    card(tk, rows).into_any_element()
}

/// The sheet open over You and the Agent, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(provider) = open
        .strip_prefix(REMOVE_KEY)
        .and_then(KeyProvider::from_key)
    {
        let title = provider.title();
        let remove = cx.listener(move |view, _: &ClickEvent, window, cx| {
            let request = format!("{:x}", std::process::id());
            if view.change_agent(
                "key-remove",
                &[("provider", provider.key()), ("request", &request)],
                window,
                cx,
            ) {
                view.close_settings_sheet(window, cx);
            }
        });
        let (tk, medium) = (look.tk, look.medium);
        let actions = vec![
            button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
            super::forms::primary_button(tk, medium, "sheet-confirm", t("Remove"), remove)
                .into_any_element(),
        ];
        return Some(
            super::forms::sheet(
                tk,
                (phrase("Remove the {} key", &[&title]).into(), None),
                Vec::new(),
                actions,
            )
            .into_any_element(),
        );
    }
    models::sheet(&open, look, cx)
        .or_else(|| schedules::sheet(&open, snap, look, cx))
        .or_else(|| routines::sheet(&open, snap, look, cx))
}
