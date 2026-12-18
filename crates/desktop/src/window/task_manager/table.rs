//! The table of the task manager: the heads of its columns, which put the rows in order, and a
//! row for each task, the one pressed chosen. A process's memory and processor use are told on the
//! first of its tasks, as Chrome's table tells them.

use design_tokens::{popup as measure, radius};
use design_ui::Ui;
use gpui::{Div, FontWeight, Stateful, div, prelude::*, px};

use super::{BrowserWindow, View};
use crate::{
    icons::icon,
    lively::Palette,
    locale::t,
    task_list::{self, Column, Row},
};

/// How wide the two columns of numbers are; the task's own takes what is left.
const MEMORY_WIDTH: f32 = 132.;
const CPU_WIDTH: f32 = 72.;
/// How high a row is.
const ROW_HEIGHT: f32 = 30.;

/// The heads of the columns and the rows under them, `room` high at the most; the rows scroll.
/// `listed` says whether Chromium has reported any task at all, for the word that stands in for
/// rows that are not there.
pub(super) fn list(
    rows: &[Row<'_>],
    listed: bool,
    view: View,
    room: f32,
    ui: Ui,
    palette: Palette,
    cx: &gpui::Context<BrowserWindow>,
) -> Div {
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
            .children(
                rows.iter()
                    .map(|row| task_row(row, view.selected == Some(row.task.id), ui, cx)),
            ),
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

/// A row: the task's name, and, on the first row of a process, the process's memory and processor
/// use. A press chooses it.
fn task_row(
    row: &Row<'_>,
    chosen: bool,
    ui: Ui,
    cx: &gpui::Context<BrowserWindow>,
) -> Stateful<Div> {
    let tk = ui.tk;
    let (task, id) = (row.task, row.task.id);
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
                .truncate()
                .font_weight(if chosen {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .child(task.title.clone()),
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
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.default_global::<View>().selected = Some(id);
            cx.notify();
        }))
}
