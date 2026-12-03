use gpui::{Div, div, prelude::*, px, rgb};

pub(super) fn render() -> Div {
    div()
        .absolute()
        .size_full()
        .flex()
        .flex_col()
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xf2f2f2))
        .rounded(px(14.))
        .child(
            div()
                .h(px(61.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(14.))
                .px(px(28.))
                .border_b_1()
                .border_color(rgb(0xf2f2f2))
                .child(bar(26., 26., 0x3c7bea))
                .child(bar(300., 36., 0xf2f2f2))
                .child(div().flex_1())
                .child(bar(70., 10., 0xededed))
                .child(bar(84., 32., 0xe6e6e6)),
        )
        .child(
            div()
                .h(px(58.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(28.))
                .children([86., 70., 96., 64.].map(|width| {
                    div()
                        .w(px(width))
                        .h(px(30.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(0xe6e6e6))
                })),
        )
        .child(
            div()
                .px(px(28.))
                .pt(px(8.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(
                    [
                        (150., 96., 90.),
                        (136., 110., 84.),
                        (160., 90., 92.),
                        (144., 104., 80.),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (title, detail, price))| result_row(index, title, detail, price)),
                ),
        )
}

fn result_row(index: usize, title: f32, detail: f32, price: f32) -> Div {
    let grey = if index == 0 { 0xe2e2e2 } else { 0xe6e6e6 };
    div()
        .h(px(92.))
        .px(px(19.))
        .rounded(px(14.))
        .flex()
        .items_center()
        .gap(px(18.))
        .border_1()
        .border_color(rgb(0xebebeb))
        .child(bar(34., 34., 0xededed))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(bar(title, 14., grey).max_w_full())
                .child(bar(detail, 10., 0xf0f0f0).max_w_full()),
        )
        .child(bar(price, 16., grey))
}

fn bar(width: f32, height: f32, color: u32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .bg(rgb(color))
}
