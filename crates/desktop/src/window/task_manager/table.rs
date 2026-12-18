//! The table of the task manager: the heads of its columns, which put the rows in order, and a
//! row for each task, the one pressed chosen. A process's memory and processor use are told on the
//! first of its tasks, as Chrome's table tells them.

use std::collections::HashMap;

use browser_core::Tab;
use design_tokens::{popup as measure, radius};
use design_ui::Ui;
use gpui::{AnyElement, ClickEvent, Div, FontWeight, Stateful, div, img, prelude::*, px};

use super::{BrowserWindow, View};
use crate::{
    icons::{self, icon, site_icon},
    lively::Palette,
    locale::t,
    task_list::{self, Column, Mark, Row},
};

/// How wide the two columns of numbers are; the task's own takes what is left.
const MEMORY_WIDTH: f32 = 148.;
const CPU_WIDTH: f32 = 72.;
/// How high a row is, and how big the icon in front of its name.
const ROW_HEIGHT: f32 = 30.;
const ICON_SIZE: f32 = 16.;

/// What the table is drawn from besides its rows.
pub(super) struct Pane<'a> {
    pub(super) view: View,
    /// Whether Chromium has reported any task at all, for the word that stands in for rows that
    /// are not there.
    pub(super) listed: bool,
    /// How high the rows may be, all of them together; they scroll.
    pub(super) room: f32,
    /// The tab each task is the page of, by the task.
    pub(super) tabs: HashMap<i64, &'a Tab>,
    pub(super) browser: &'a BrowserWindow,
    pub(super) ui: Ui,
    pub(super) palette: Palette,
}

/// The heads of the columns and the rows under them.
pub(super) fn list(rows: &[Row<'_>], pane: &Pane<'_>, cx: &gpui::Context<BrowserWindow>) -> Div {
    let Pane {
        view,
        listed,
        room,
        ui,
        palette,
        ..
    } = *pane;
    let tk = ui.tk;
    let table = div()
        .flex()
        .flex_col()
        .mx(px(10.))
        .child(head(view, ui, palette, cx));
    if rows.is_empty() {
        return table.child(
            div()
                .h(px(ROW_HEIGHT * 2.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(tk.ink_tertiary)
                .child(if listed {
                    t("No tasks match.")
                } else {
                    t("Waiting for Chromium tasks…")
                }),
        );
    }
    table.child(
        div()
            .id("task-rows")
            .max_h(px(room))
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pt(px(4.))
            .children(rows.iter().map(|row| task_row(row, pane, cx))),
    )
}

/// The heads: the name, the memory and the processor use, each a button that puts the rows in
/// order by its column, the one they are in order by marked with a caret.
fn head(view: View, ui: Ui, palette: Palette, cx: &gpui::Context<BrowserWindow>) -> Div {
    div()
        .flex_none()
        .h(px(32.))
        .flex()
        .items_center()
        .rounded(radius::button(32.))
        .bg(ui.tk.tile)
        .child(head_cell(
            Column::Task,
            t("Task"),
            None,
            view,
            ui,
            palette,
            cx,
        ))
        .child(head_cell(
            Column::Memory,
            t("Memory footprint"),
            Some(MEMORY_WIDTH),
            view,
            ui,
            palette,
            cx,
        ))
        .child(head_cell(
            Column::Cpu,
            t("CPU"),
            Some(CPU_WIDTH),
            view,
            ui,
            palette,
            cx,
        ))
}

fn head_cell(
    column: Column,
    label: &'static str,
    width: Option<f32>,
    view: View,
    ui: Ui,
    palette: Palette,
    cx: &gpui::Context<BrowserWindow>,
) -> Stateful<Div> {
    let tk = ui.tk;
    let sorted = view.sort.filter(|sort| sort.column == column);
    div()
        .id(("task-head", column as usize))
        .h_full()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(radius::button(32.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(ui.medium)
        .text_color(tk.ink_secondary)
        .cursor_pointer()
        .hover(move |style| style.bg(tk.hover_ghost))
        .when_some(width, |cell, width| {
            cell.flex_none().w(px(width)).justify_end()
        })
        .when(width.is_none(), |cell| cell.flex_1().min_w_0())
        .child(label)
        .when_some(sorted, |cell, sort| {
            cell.child(icon(
                if sort.ascending {
                    "menu-chevron-up"
                } else {
                    "menu-chevron-down"
                },
                10.,
                palette.icon,
            ))
        })
        .on_click(cx.listener(move |_, _, _, cx| {
            let view = cx.default_global::<View>();
            view.sort = task_list::toggled(view.sort, column);
            cx.notify();
        }))
}

/// A row: the task's icon and name, and, on the first row of a process, the process's memory and
/// processor use. A press chooses it; a second press at once, on the page of a tab, goes to the
/// tab, as a double press does in Chrome's.
fn task_row(row: &Row<'_>, pane: &Pane<'_>, cx: &gpui::Context<BrowserWindow>) -> Stateful<Div> {
    let tk = pane.ui.tk;
    let (task, id) = (row.task, row.task.id);
    let chosen = pane.view.selected == Some(id);
    let tab = pane.tabs.get(&id).copied();
    let tab_id = tab.map(|tab| tab.id);
    let number = |text: String, width: f32| {
        div()
            .flex_none()
            .w(px(width))
            .px(px(10.))
            .flex()
            .justify_end()
            .text_color(tk.ink_secondary)
            .child(text)
    };
    div()
        .id(("task", id as u64))
        .flex_none()
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .rounded(measure::ROW_RADIUS)
        .text_size(px(13.))
        .line_height(px(18.))
        .cursor_pointer()
        .when(chosen, |row| row.bg(tk.fill_chip))
        .when(!chosen, |row| {
            row.hover(move |style| style.bg(tk.hover_ghost))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(ICON_SIZE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(task_icon(task.kind, tab, pane)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(if chosen {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .child(task.title.clone()),
                ),
        )
        .child(number(
            if row.leads {
                task_list::memory_text(task.bytes)
            } else {
                String::new()
            },
            MEMORY_WIDTH,
        ))
        .child(number(
            if row.leads {
                task_list::cpu_text(task)
            } else {
                String::new()
            },
            CPU_WIDTH,
        ))
        .on_click(cx.listener(move |browser, event: &ClickEvent, window, cx| {
            cx.default_global::<View>().selected = Some(id);
            match tab_id {
                Some(tab) if event.click_count() >= 2 => {
                    browser.activate_search_result(tab, window, cx);
                }
                _ => cx.notify(),
            }
        }))
}

/// The icon in front of a task: the tab's own for the page of a tab, a glyph for the rest.
fn task_icon(kind: engine_cef::TaskKind, tab: Option<&Tab>, pane: &Pane<'_>) -> AnyElement {
    let palette = pane.palette;
    match (task_list::mark(kind, tab.is_some()), tab) {
        (Mark::Tab, Some(tab)) => match pane.browser.favicon(tab) {
            Some(image) => img(image)
                .size(px(ICON_SIZE))
                .rounded(px(4.))
                .into_any_element(),
            None => site_icon(&tab.address, ICON_SIZE, palette.icon, palette.dark),
        },
        (Mark::Extension, _) => icon("extension", ICON_SIZE, palette.icon).into_any_element(),
        (Mark::Browser, _) => icons::mark(ICON_SIZE).into_any_element(),
        _ => icon("globe", ICON_SIZE, palette.icon).into_any_element(),
    }
}
