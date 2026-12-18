use std::time::Duration;

use engine_cef::Engine;
use gpui::{Context, Div, Timer, Window, div, prelude::*, px, rgb};

use crate::{lively::Palette, memory_size::megabytes, window::BrowserWindow};

use super::{Popup, body, detail, row, scroll};

impl BrowserWindow {
    pub(crate) fn show_task_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_popup();
        self.toggle_popup(Popup::TaskManager, window, cx);
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_secs(1)).await;
                if !matches!(
                    view.update_in(cx, |view, _, cx| {
                        if view.popup != Some(Popup::TaskManager) {
                            return false;
                        }
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
    }
}

pub(super) fn panel(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let mut tasks = Engine::browser_tasks();
    tasks.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    body("Task Manager", palette)
        .when(tasks.is_empty(), |panel| {
            panel.child(detail("Waiting for Chromium tasks…", palette))
        })
        .child(
            scroll("chromium-tasks").children(tasks.into_iter().map(|task| {
                // Below zero is a memory Chromium has not measured yet.
                let memory = if task.bytes < 0 {
                    "—".to_owned()
                } else {
                    megabytes(task.bytes)
                };
                let usage = format!("{:.1}% CPU · {memory}", task.cpu.max(0.));
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(4.))
                    .border_b_1()
                    .border_color(rgb(palette.line))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(detail(task.title, palette)),
                    )
                    .child(detail(usage, palette))
                    .when(task.can_end, |item| {
                        item.child(
                            row(("end-task", task.id as u64), "close", "End", palette).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    Engine::end_browser_task(task.id);
                                    cx.notify();
                                }),
                            ),
                        )
                    })
            })),
        )
}
