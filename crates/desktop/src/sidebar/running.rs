use gpui::{Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
};

use super::components::{TASK, bubble, site_chip};

pub(super) fn render(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(bubble(TASK, palette))
        .child(
            palette
                .card()
                .px(px(14.))
                .py(px(12.))
                .shadow(palette.tab_lift())
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(site_chip("F", "flights.example", palette))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(palette.muted))
                                .child("Step 5"),
                        ),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(12.5))
                        .line_height(px(17.5))
                        .text_color(rgb(palette.muted))
                        .child("Done when the cheapest March nonstop is on the screen."),
                )
                .child(step_list(palette, true).mt(px(12.))),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(14.))
                .text_color(rgb(palette.muted))
                .child("The page stays where Sid leaves it. ⌘K hides this panel; the run goes on."),
        )
}

pub(super) fn step_list(palette: Palette, running: bool) -> Div {
    let completed = [
        "Opened flights.example",
        "Typed Seoul and Lisbon into From and To",
        "Picked March in the calendar",
        "Chose Nonstop in the filters",
    ];
    let mut steps =
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(completed.into_iter().enumerate().map(|(index, text)| {
                step(text, palette, false, index < completed.len() - 1 || running)
            }));
    if running {
        steps = steps.child(
            div()
                .flex()
                .flex_col()
                .child(step("Sorting the fares by price", palette, true, false))
                .child(
                    div()
                        .pl(px(28.))
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(rgb(palette.muted))
                        .child("Clicked “Cheapest first”"),
                ),
        );
    } else {
        steps = steps.child(step("Sorted the fares by price", palette, false, false));
    }
    steps
}

fn step(text: &'static str, palette: Palette, active: bool, rail: bool) -> Div {
    let mark = if active {
        icon("spinner", 20., ACCENT)
    } else {
        icon("check", 13., palette.mint)
    };
    let color = if active { ACCENT } else { palette.mint };
    let badge = div()
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgba((color << 8) | 0x20))
        .child(mark);
    let mut row = div()
        .relative()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(badge)
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(if active { palette.ink } else { 0x484848 }))
                .child(text),
        );
    if rail {
        row = row.child(
            div()
                .absolute()
                .left(px(8.5))
                .top(px(19.))
                .w(px(1.))
                .h(px(10.))
                .bg(rgb(palette.line)),
        );
    }
    row
}
