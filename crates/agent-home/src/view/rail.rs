//! The day, at the left (docs/full-agent-harness.md §3.2, §11.3 W5, §12.4): the rail the canvas draws on the ground
//! itself. Its head says which day it is, three counts say what is left of it, and the lines of the day the harness
//! ordered follow section by section, each with its hour, a mark of what sort it is and what it offers (`lines.rs`);
//! where now is, a line says so. An empty section says how to fill it.

mod lines;
mod rows;

use std::time::{SystemTime, UNIX_EPOCH};

use design_tokens::{Fills, full};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};
pub(super) use lines::{Act, actions};
pub(super) use rows::act_button;
use rows::{now_line, row};
use sid_harness::mission::agenda::{Item, Kind, Section, Source};
use time::UtcOffset;

use super::{header, parts::link};
use crate::named::Named as _;
use crate::{AgentHome, home::SettingsPage, theme::SfTheme, when};

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

pub(super) fn offset() -> UtcOffset {
    sid_harness::tools::clock::local_now().offset()
}

/// The small line under a line's words: when it was asked, how long it has worked, when it comes.
pub(super) fn meta_of(item: &Item, now: u64, offset: UtcOffset) -> String {
    lines::meta(item, now, offset)
}

pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let (now, offset) = (now_ms(), offset());
    let t = theme.t;
    div()
        .named(|| "fa-rail".into())
        .flex_none()
        .w(full::RAIL_WIDTH)
        .h_full()
        .pl(full::RAIL_PAD_LEFT)
        .pr(full::RAIL_PAD)
        .py(full::RAIL_PAD)
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex_none()
                .h(full::HEADER_HEIGHT)
                .pl(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_none().w(px(header::inset(window))).h_full())
                .child(header::drag("fa-drag-left", cx))
                .child(header::tabs(theme, cx)),
        )
        .child(
            div()
                .flex_none()
                .px(px(10.))
                .pt(px(8.))
                .pb(px(6.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.ink_secondary)
                        .child("Your day"),
                )
                .child(
                    div()
                        .text_size(px(28.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(when::weekday(now, offset))),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(t.ink_secondary)
                        .child(SharedString::from(format!(
                            "{} · {}",
                            when::date_long(now, offset),
                            when::clock(now, offset)
                        ))),
                ),
        )
        .child(counts(home, now, theme))
        .child(
            div()
                .id("fa-today-lines")
                .named(|| "fa-today-lines".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .mx(px(-4.))
                .px(px(4.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .children(sections(home, now, offset, theme, cx)),
        )
}

/// What is left of the day, in three counts.
fn counts(home: &AgentHome, now: u64, theme: SfTheme) -> Div {
    let day = &home.day.items;
    let events = day
        .iter()
        .filter(|item| {
            item.section == Section::Upcoming
                && matches!(item.kind, Kind::Event { .. })
                && item.at_ms.is_none_or(|at| at + 60_000 >= now)
        })
        .count();
    let reminders = day
        .iter()
        .filter(|item| matches!(item.source, Source::Reminder { .. }))
        .count();
    let missions = home
        .missions
        .iter()
        .filter(|mission| mission.card.standing.is_live())
        .count();
    let count = |number: usize, words: &'static str| {
        div()
            .flex_1()
            .min_w_0()
            .px(px(8.))
            .py(px(6.))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(Fills::of(theme.dark).tab_wash)
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(number.to_string())),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink2)
                    .child(words),
            )
    };
    div()
        .flex_none()
        .flex()
        .gap(px(6.))
        .px(px(8.))
        .pt(px(2.))
        .pb(px(6.))
        .child(count(events, "Events left"))
        .child(count(reminders, "Reminders"))
        .child(count(missions, "Missions"))
}

/// The rail's lines: each section under its head, in the order the harness gave them.
fn sections(
    home: &AgentHome,
    now: u64,
    offset: UtcOffset,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Vec<AnyElement> {
    let mut out = Vec::new();
    for section in [
        Section::NeedsYou,
        Section::Running,
        Section::Upcoming,
        Section::Reminders,
        Section::Routines,
    ] {
        let items: Vec<&Item> = home
            .day
            .items
            .iter()
            .filter(|item| item.section == section)
            .collect();
        // What waits and what works show only when there is some.
        if items.is_empty() && matches!(section, Section::NeedsYou | Section::Running) {
            continue;
        }
        out.push(head(section, items.len(), theme).into_any_element());
        if items.is_empty() {
            out.push(empty(section, home.day.calendar, theme, cx).into_any_element());
        }
        // Where now is among what is to come.
        let mut said_now = section != Section::Upcoming;
        for item in items {
            if !said_now && item.at_ms.is_some_and(|at| at >= now) {
                said_now = true;
                out.push(now_line(now, offset).into_any_element());
            }
            out.push(row(item, now, offset, theme, cx).into_any_element());
        }
    }
    out
}

/// A section's head: its name, a line and how many it has.
fn head(section: Section, count: usize, theme: SfTheme) -> Div {
    let name = match section {
        Section::NeedsYou => "Needs you",
        Section::Running => "Running",
        Section::Upcoming => "Upcoming",
        Section::Reminders => "Reminders",
        Section::Routines => "Routines",
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pt(px(14.))
        .pb(px(4.))
        .pl(px(10.))
        .pr(px(8.))
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::BOLD)
                .child(name),
        )
        .child(div().flex_1().h(px(1.)).bg(theme.t.hairline))
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if section == Section::NeedsYou {
                    theme.t.waiting
                } else {
                    theme.ink2
                })
                .child(SharedString::from(count.to_string())),
        )
}

/// An empty Upcoming, Reminders or Routines, saying what would fill it and where.
fn empty(section: Section, calendar: bool, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let (text, to) = match section {
        Section::Upcoming => (
            "Nothing in the next two days.",
            (!calendar).then_some(("Connect Google Calendar", SettingsPage::Apps)),
        ),
        Section::Reminders => (
            "No reminders. Ask Sid to remind you of something, or add one.",
            Some(("Add a reminder", SettingsPage::Tasks)),
        ),
        _ => (
            "No scheduled tasks yet.",
            Some(("Schedule a task", SettingsPage::Tasks)),
        ),
    };
    div()
        .flex_none()
        .px(px(10.))
        .pb(px(6.))
        .flex()
        .flex_col()
        .items_start()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(theme.ink2)
        .child(text)
        .children(to.map(|(words, page)| {
            link(
                SharedString::from(format!("fa-today-{words}")),
                words,
                theme,
                cx.listener(move |home, _, _, cx| home.open_settings(page, cx)),
            )
        }))
}
