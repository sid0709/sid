use std::sync::atomic::Ordering;

use design_tokens::{Tokens, radius};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use super::{BackgroundRun, BrowserWindow, FinishedRun, MAX_ACTIVE, elapsed};
use crate::{
    lively::Palette,
    locale::{phrase, t},
    window::scheduled::ScheduledRunView,
};

impl BrowserWindow {
    pub(crate) fn render_runs(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let task_count = self.run_slots_in_use();
        let site = self
            .tabs
            .active()
            .and_then(|tab| browser_core::web_host(&tab.address));
        let detail = site.as_deref().map_or_else(
            || t("Open a website to start a background run.").to_owned(),
            |site| {
                phrase(
                    "Sid will use a new tab on {} and ask before changing a page.",
                    &[&site],
                )
            },
        );
        let ready = self.uses_ai() && self.run_slot_available() && site.is_some();
        let start = primary("background-run-start", t("Start run"), palette)
            .when(ready, |button| {
                button.on_click(cx.listener(|browser, _, _, cx| browser.start_parallel_run(cx)))
            })
            .when(!ready, |button| button.cursor_default().opacity(0.5));
        let tokens = Tokens::of(palette.dark);
        let composer = card_frame(palette)
            .child(div().text_color(rgb(palette.muted)).child(detail))
            .child(
                div()
                    .rounded(radius::FIELD)
                    .bg(tokens.fill_chip)
                    .px(px(12.))
                    .py(px(9.))
                    .child(self.runs.input.clone()),
            )
            .children(
                self.runs
                    .error
                    .as_ref()
                    .map(|error| div().text_color(rgb(palette.amber)).child(error.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_color(rgb(palette.muted))
                            .child(phrase("{} of {} runs active", &[&task_count, &MAX_ACTIVE])),
                    )
                    .child(start),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(13.))
            .line_height(px(18.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .line_height(px(24.))
                            .child(t("Agent runs")),
                    )
                    .child(
                        action("background-run-history", t("Run history"), palette).on_click(
                            cx.listener(|browser, _, window, cx| {
                                browser.open_builtin("sid://settings/system/runs", window, cx);
                            }),
                        ),
                    ),
            )
            .child(composer)
            .children(self.runs.active.iter().map(|run| active(run, palette, cx)))
            .children(
                self.scheduled_run_views()
                    .map(|run| scheduled(run, palette, cx)),
            )
            .children(
                self.runs
                    .finished
                    .iter()
                    .map(|run| finished(run, self, palette, cx)),
            )
    }
}

fn scheduled(run: ScheduledRunView<'_>, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let status = if run.paused {
        t("Paused")
    } else if run.waiting {
        t("Waiting for approval")
    } else {
        t("Running")
    };
    let label = phrase("Scheduled · {}", &[&run.title]);
    let tab = run.tab;
    let id = |action| format!("scheduled-run-{}-{action}", tab.value());
    card(label, status, run.elapsed, palette)
        .child(
            div()
                .text_color(rgb(palette.muted))
                .child(run.step.to_owned()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(5.))
                .child(action(id("open"), t("Open tab"), palette).on_click(
                    cx.listener(move |browser, _, window, cx| browser.show_only(tab, window, cx)),
                ))
                .child(
                    action(
                        id("pause"),
                        if run.paused { t("Resume") } else { t("Pause") },
                        palette,
                    )
                    .on_click(
                        cx.listener(move |browser, _, _, cx| {
                            browser.toggle_scheduled_pause(tab, cx)
                        }),
                    ),
                )
                .child(
                    action(id("cancel"), t("Cancel"), palette).on_click(cx.listener(
                        move |browser, _, window, cx| browser.cancel_scheduled_run(tab, window, cx),
                    )),
                )
                .when(run.waiting, |row| {
                    row.child(
                        action(id("approval"), t("Scheduled tasks"), palette).on_click(
                            cx.listener(|browser, _, window, cx| {
                                browser.open_builtin("sid://settings/agent", window, cx);
                            }),
                        ),
                    )
                }),
        )
}

fn active(run: &BackgroundRun, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let tab = run.run.tab;
    let paused = run.paused.load(Ordering::Acquire);
    let status = if paused {
        t("Paused")
    } else if run.approval.is_some() {
        t("Waiting for approval")
    } else {
        t("Running")
    };
    let id = |suffix: &str| format!("background-run-{}-{suffix}", tab.value());
    let mut row = card(run.title.clone(), status, run.run.elapsed(), palette)
        .child(div().text_color(rgb(palette.muted)).child(run.step.clone()));
    if let Some(question) = &run.approval {
        let approval_id = question.id;
        let approval = div()
            .p(px(10.))
            .rounded(radius::FIELD)
            .bg(Tokens::of(palette.dark).waiting_wash)
            .children(
                browser_core::web_host(&question.address)
                    .map(|host| div().text_color(rgb(palette.muted)).child(host)),
            )
            .child(question.text.clone());
        row = row.child(if paused {
            approval
        } else {
            approval.child(
                div()
                    .pt(px(6.))
                    .flex()
                    .gap(px(5.))
                    .child(
                        primary(
                            id(&format!("allow-{approval_id}")),
                            t("Allow once"),
                            palette,
                        )
                        .on_click(cx.listener(move |browser, _, _, cx| {
                            browser.answer_parallel_run(tab, approval_id, true, cx)
                        })),
                    )
                    .child(
                        action(id(&format!("skip-{approval_id}")), t("Skip"), palette).on_click(
                            cx.listener(move |browser, _, _, cx| {
                                browser.answer_parallel_run(tab, approval_id, false, cx)
                            }),
                        ),
                    ),
            )
        });
    }
    row.child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(5.))
            .child(action(id("open"), t("Open tab"), palette).on_click(
                cx.listener(move |browser, _, window, cx| browser.show_only(tab, window, cx)),
            ))
            .child(
                action(
                    id("pause"),
                    if paused { t("Resume") } else { t("Pause") },
                    palette,
                )
                .on_click(
                    cx.listener(move |browser, _, _, cx| browser.toggle_parallel_pause(tab, cx)),
                ),
            )
            .child(action(id("cancel"), t("Cancel"), palette).on_click(
                cx.listener(move |browser, _, _, cx| browser.cancel_parallel_run(tab, cx)),
            )),
    )
}

fn finished(
    run: &FinishedRun,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let status = t(run.result.ending.label());
    let text = run.result.ending.summary();
    let tab = run.tab;
    let page_exists = browser.tabs.iter().any(|item| item.id == tab);
    let trace = format!("sid://settings/system/runs?run={}", run.trace);
    card(run.title.clone(), status, run.result.elapsed, palette)
        .when(!text.is_empty(), |row| {
            row.child(div().text_color(rgb(palette.muted)).child(text.to_owned()))
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(5.))
                .when(page_exists, |row| {
                    row.child(
                        action(
                            format!("finished-run-open-{}", tab.value()),
                            t("Open tab"),
                            palette,
                        )
                        .on_click(cx.listener(
                            move |browser, _, window, cx| browser.show_only(tab, window, cx),
                        )),
                    )
                })
                .child(
                    action(
                        format!("finished-run-trace-{}", tab.value()),
                        t("View steps"),
                        palette,
                    )
                    .on_click(cx.listener(move |browser, _, window, cx| {
                        browser.open_builtin(&trace, window, cx)
                    })),
                ),
        )
}

/// A card of the runs, as the canvas draws one: warm, with a hairline.
fn card_frame(palette: Palette) -> Div {
    let tokens = Tokens::of(palette.dark);
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(13.))
        .rounded(radius::CARD)
        .bg(tokens.panel)
        .border_1()
        .border_color(tokens.hairline_card)
}

fn card(title: String, status: &'static str, seconds: u64, palette: Palette) -> Div {
    card_frame(palette)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(15.))
                .line_height(px(20.))
                .child(title),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_color(rgb(palette.muted))
                .child(status)
                .child(elapsed(seconds)),
        )
}

/// A button with a control line, for what a run can be told to do.
fn action(id: impl Into<SharedString>, label: &'static str, palette: Palette) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(id.into())
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::button(28.))
        .border_1()
        .border_color(tokens.hairline_strong)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens.ink)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .child(label)
}

/// The button of the one thing to press: ink.
fn primary(id: impl Into<SharedString>, label: &'static str, palette: Palette) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(id.into())
        .h(px(28.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(radius::button(28.))
        .bg(tokens.primary)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens.on_primary)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.primary_hover))
        .child(label)
}
