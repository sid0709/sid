//! Today, the left panel (docs/full-agent-harness.md §3.2, §11.3 W5, §12.4): the day the harness ordered, section by
//! section, over a line of the hours with what comes up marked on it. Each line offers what its section and source
//! are for (`lines.rs`); an empty section says how to fill it.

mod lines;

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use lines::{Act, actions, icon, meta};
use sid_harness::mission::agenda::{Item, Kind, Section, Source};
use time::UtcOffset;

use super::parts::{button, link, panel};
use crate::{
    AgentHome,
    assets::sf_icon,
    home::SettingsPage,
    theme::{SfTheme, clear},
    when,
};

/// The hours the line of the day spans, in minutes: from 8 in the morning to 10 at night.
const FROM: f64 = 8.0 * 60.0;
const TO: f64 = 22.0 * 60.0;
/// The most moments the line marks.
const MARKS: usize = 4;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn offset() -> UtcOffset {
    sid_harness::tools::clock::local_now().offset()
}

/// Where a minute of the day is on the line, from 0 to 1.
fn place(minute: f64) -> f32 {
    ((minute - FROM) / (TO - FROM)).clamp(0.0, 1.0) as f32
}

pub(super) fn render(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let (now, offset) = (now_ms(), offset());
    let minute = when::minute_today(now, now, offset).unwrap_or(FROM);
    let marks: Vec<(f32, SharedString)> = home
        .day
        .items
        .iter()
        .filter(|item| {
            item.section == Section::Upcoming && !matches!(item.kind, Kind::Event { all_day: true })
        })
        .filter_map(|item| {
            let at = item.at_ms?;
            let minute = when::minute_today(now, at, offset)?;
            let words = when::clock(at, offset);
            let short = words
                .trim_end_matches(" AM")
                .trim_end_matches(" PM")
                .to_owned();
            Some((place(minute), SharedString::from(short)))
        })
        .take(MARKS)
        .collect();
    panel(theme)
        .size_full()
        .child(
            div()
                .flex_none()
                .px(px(20.))
                .pt(px(18.))
                .pb(px(8.))
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Today"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.ink3)
                        .child(SharedString::from(when::date_line(now, offset))),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .px(px(9.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(theme.raise)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink2)
                        .child(SharedString::from(when::clock(now, offset))),
                ),
        )
        .child(hours(place(minute), marks, theme))
        .child(
            div()
                .id("fa-today-lines")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(12.))
                .pb(px(14.))
                .flex()
                .flex_col()
                .children(sections(home, now, offset, theme, cx)),
        )
}

/// The line of the hours: what is past, where now is, and the moments that come up today.
fn hours(now: f32, marks: Vec<(f32, SharedString)>, theme: SfTheme) -> Div {
    const WIDTH: f32 = super::LEFT - 44.0;
    div()
        .relative()
        .flex_none()
        .mx(px(22.))
        .mb(px(4.))
        .h(px(40.))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(14.))
                .h(px(3.))
                .rounded_full()
                .bg(theme.hair2),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(14.))
                .w(px((now * WIDTH).max(2.0)))
                .h(px(3.))
                .rounded_full()
                .bg(theme.accm),
        )
        .children(marks.into_iter().flat_map(|(at, words)| {
            let x = at * WIDTH;
            [
                div()
                    .absolute()
                    .left(px(x - 5.0))
                    .top(px(10.5))
                    .size(px(10.))
                    .rounded(px(3.))
                    .bg(theme.card)
                    .border(px(1.5))
                    .border_color(theme.ink3),
                div()
                    .absolute()
                    .left(px((x - 24.0).clamp(0.0, WIDTH - 48.0)))
                    .top(px(23.))
                    .w(px(48.))
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(theme.ink3)
                    .child(words),
            ]
        }))
        .child(
            div()
                .absolute()
                .left(px((now * WIDTH - 7.5).clamp(0.0, WIDTH - 15.0)))
                .top(px(8.))
                .size(px(15.))
                .rounded_full()
                .bg(theme.acc)
                .border(px(3.))
                .border_color(theme.card)
                .shadow(vec![theme.ring(theme.accs, 4.0)]),
        )
}

/// The rail's lines: each section under its header, in the order the harness gave them.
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
        out.push(header(section, items.len(), theme).into_any_element());
        if items.is_empty() {
            out.push(empty(section, home.day.calendar, theme, cx).into_any_element());
        }
        out.extend(
            items
                .into_iter()
                .map(|item| row(item, now, offset, theme, cx).into_any_element()),
        );
    }
    out
}

fn header(section: Section, count: usize, theme: SfTheme) -> Div {
    let name = match section {
        Section::NeedsYou => "Needs you",
        Section::Running => "Running",
        Section::Upcoming => "Upcoming",
        Section::Reminders => "Reminders",
        Section::Routines => "Routines",
    };
    div()
        .flex_none()
        .px(px(8.))
        .pt(px(14.))
        .pb(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.ink3)
        .child(name)
        .when(section == Section::NeedsYou, |header| {
            header.child(
                div()
                    .min_w(px(18.))
                    .px(px(6.))
                    .rounded_full()
                    .bg(theme.acc)
                    .text_size(px(12.))
                    .text_color(theme.on)
                    .flex()
                    .justify_center()
                    .child(SharedString::from(count.to_string())),
            )
        })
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
        .px(px(8.))
        .pb(px(6.))
        .flex()
        .flex_col()
        .items_start()
        .text_size(px(13.))
        .text_color(theme.ink3)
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

fn row(item: &Item, now: u64, offset: UtcOffset, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let key = item.key();
    let waits = item.section == Section::NeedsYou;
    let buttons = actions(item, now, offset);
    div()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(12.))
        .px(px(8.))
        .py(px(10.))
        .rounded(px(14.))
        .bg(if waits { theme.accs } else { clear() })
        .child(
            div()
                .size(px(32.))
                .mt(px(1.))
                .flex_none()
                .rounded(px(11.))
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.card)
                .border_1()
                .border_color(if waits { theme.accm } else { theme.hair })
                .child(sf_icon(
                    icon(&item.kind),
                    16.0,
                    if waits { theme.act } else { theme.ink2 },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(SharedString::from(item.title.clone())),
                )
                .when(!item.detail.is_empty(), |body| {
                    body.child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.ink2)
                            .line_clamp(2)
                            .child(SharedString::from(item.detail.clone())),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.ink3)
                        .child(SharedString::from(meta(item, now, offset))),
                )
                .when(!buttons.is_empty(), |body| {
                    body.child(div().mt(px(8.)).flex().flex_wrap().gap(px(6.)).children(
                        buttons.into_iter().map(|(words, act, primary)| {
                            act_button(&key, &item.source, words, act, primary, theme, cx)
                        }),
                    ))
                }),
        )
}

fn act_button(
    key: &str,
    source: &Source,
    words: &'static str,
    act: Act,
    primary: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let source = source.clone();
    button(
        SharedString::from(format!("fa-today-{key}-{words}")),
        words,
        primary,
        theme,
        cx.listener(move |home, _, window, cx| match &act {
            Act::Do(action) => home.act_on_today(&source, *action, cx),
            Act::Prepare(goal) => home.prepare_for(goal.clone(), window, cx),
        }),
    )
}
