//! The agent's run history: each run kept in the runs folder with its task, and on its own page
//! every step the model took (what it saw, what it said, what it did) beside the screen it looked
//! at. The folder is read away from the window's thread (`window/run_history.rs`); its rows and
//! words are the page's (`pages/settings/runs.rs`).

use design_ui::{Detail, LinkLine, Row, Shot};
use gpui::{AnyElement, Context, prelude::*};

use super::super::{
    Look,
    parts::{card, link_row, plain, row},
    wire::{go, open_tab},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{
        BrowserWindow,
        run_history::{List, Run, View},
    },
};

pub(super) fn render(
    _: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let one = |label: &'static str, line: Option<&'static str>| {
        vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t(label),
                    line.map(|line| t(line).into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ]
    };
    match look.browser.run_history(cx) {
        // A private window keeps none.
        None => one("Runs are kept in regular windows.", None),
        Some(None) => one("Checking…", None),
        Some(Some(view)) => match &*view {
            View::List(list) => runs(list, look, cx),
            View::Run(run) => single(run, look, cx),
            View::Missing => one("No such run", None),
        },
    }
}

/// The runs, newest first, each leading to its page.
fn runs(list: &List, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let note = (list.short > 0).then(|| {
        row(
            tk,
            medium,
            phrase(
                if list.short == 1 {
                    "{} short task kept no steps"
                } else {
                    "{} short tasks kept no steps"
                },
                &[&list.short],
            ),
            Some(t("Answers given in one go, such as rewriting a selection or a question about your history, and runs that ended before their first step, are not listed.").into()),
            Vec::new(),
        )
    });
    if list.rows.is_empty() {
        let none = row(
            tk,
            medium,
            t("No runs kept yet"),
            Some(t("Each agent run's task, steps and screens appear here.").into()),
            Vec::new(),
        );
        return vec![card(tk, std::iter::once(none).chain(note).collect()).into_any_element()];
    }
    let rows = list.rows.iter().enumerate().map(|(index, run)| {
        let steps = phrase(
            if run.steps == 1 {
                "{} · {} step"
            } else {
                "{} · {} steps"
            },
            &[&run.started, &run.steps],
        );
        let detail = match run.ending {
            Some(ending) => format!("{} · {steps}", t(ending)),
            None => steps,
        };
        link_row(
            tk,
            medium,
            ("run", index),
            (run.task.clone().into(), Some(detail.into())),
            None,
            go(cx, format!("sid://settings/system/runs?run={}", run.name)),
        )
    });
    vec![card(tk, rows.chain(note).collect()).into_any_element()]
}

/// One run: its task, what a scheduled task found, how it ended, and its steps with their screens.
fn single(run: &Run, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let ui = design_ui::Ui { tk, medium };
    let mut rows = vec![row(
        tk,
        medium,
        run.task.clone(),
        Some(run.started.clone().into()),
        Vec::new(),
    )];
    if let Some(found) = &run.scheduled {
        let mut shown =
            Row::new(ui, t("Result of the scheduled task")).detail(found.summary.clone());
        if !found.links.is_empty() {
            shown = shown.under(Detail::new(plain(tk), t("Pages it visited")));
            for (index, link) in found.links.iter().enumerate() {
                shown = shown.under(LinkLine::new(
                    plain(tk),
                    ("run-link", index),
                    link.clone(),
                    open_tab(cx, link.clone()),
                ));
            }
        }
        rows.push(shown.top().into_any_element());
    }
    if let Some(done) = &run.finished {
        rows.push(
            Row::new(ui, t(done.ending))
                .detail(done.summary.clone())
                .top()
                .into_any_element(),
        );
    }
    if run.steps.is_empty() {
        rows.push(row(
            tk,
            medium,
            t("This run kept no steps."),
            Some(t("It was answered in one go, or it ended before its first step.").into()),
            Vec::new(),
        ));
    }
    for step in &run.steps {
        let said = match (step.said.is_empty(), step.actions.is_empty()) {
            (false, false) => format!("{}\n{}", step.said, step.actions),
            (true, _) => step.actions.clone(),
            (_, true) => step.said.clone(),
        };
        let mut shown = Row::new(ui, phrase("Step {} · {}", &[&step.number, &step.status]))
            .detail(said)
            .top();
        if let Some(screen) = &step.screen {
            shown = shown.under(Shot::new(screen.clone()));
        }
        rows.push(shown.into_any_element());
    }
    if let Some(screen) = &run.closing {
        rows.push(
            Row::new(ui, t("Where the run ended"))
                .under(Shot::new(screen.clone()))
                .top()
                .into_any_element(),
        );
    }
    vec![card(tk, rows).into_any_element()]
}
