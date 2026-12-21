//! Settings > You and the Agent: whether the OpenRouter key can be used and the money left for
//! it, and the switch that puts that money in the agent panel's header.

use std::time::Duration;

use design_ui::Value;
use gpui::{AnyElement, Context, IntoElement as _};

use super::agent_change;
use crate::{
    agent_settings::{
        AgentHub,
        spend::{CREDITS, Credit, dollars},
    },
    locale::{phrase, t},
    pages::AgentView,
    viewport::native_settings::{
        Look,
        parts::{button, plain, row, switch},
        wire::{go, turned},
    },
    window::BrowserWindow,
};

pub(super) fn rows(view: &AgentView, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    // Asked when the section shows, and not again within two minutes.
    cx.global::<AgentHub>().refresh_spend(false, Duration::ZERO);
    let (status, detail) = said(view.credit);
    let value = Value::new(plain(tk), status).into_any_element();
    let check = button(
        tk,
        medium,
        "agent-credit-check",
        t("Check again"),
        agent_change(cx, "balance-check", Vec::new()),
    );
    let add = button(
        tk,
        medium,
        "agent-credit-add",
        t("Add credits"),
        go(cx, CREDITS.to_owned()),
    );
    let show = view.settings.show_balance;
    let toggle = switch(
        tk,
        "agent-credit-show",
        show,
        agent_change(cx, "balance", vec![("value", turned(show).into())]),
    );
    vec![
        row(
            tk,
            medium,
            t("OpenRouter credit"),
            Some(detail.into()),
            vec![value, check.into_any_element(), add.into_any_element()],
        ),
        row(
            tk,
            medium,
            t("Show the money left in the agent panel"),
            Some(t("Off, the panel shows what the key spent today.").into()),
            vec![toggle.into_any_element()],
        ),
    ]
}

/// The few words of the key's state, and the line that says more.
fn said(credit: Credit) -> (String, &'static str) {
    match credit {
        Credit::Checking => (t("Checking…").to_owned(), t("Asking OpenRouter.")),
        Credit::Available(Some(left)) => (
            phrase("{} left", &[&dollars(left)]),
            t("Available: the agent can use this key."),
        ),
        Credit::Available(None) => (
            t("Available").to_owned(),
            t(
                "OpenRouter does not tell this key how much money is left. Set a spending limit on the key to see what is left of it.",
            ),
        ),
        Credit::Empty => (
            t("Out of credit").to_owned(),
            t("Add credits on OpenRouter, or raise the key’s limit."),
        ),
        Credit::Refused => (
            t("Key refused").to_owned(),
            t("OpenRouter does not take this key. Paste a new one above."),
        ),
        Credit::Unreachable => (
            t("Not known").to_owned(),
            t("OpenRouter could not be reached."),
        ),
    }
}
