use gpui::{Div, FontWeight, div, prelude::*, px, relative, rgb};

use crate::lively::Palette;

pub(super) fn fare_table(palette: Palette) -> Div {
    let header = ["Date", "Fare", "Stops"];
    let rows = [
        ["14 Mar", "₩612,400", "Nonstop"],
        ["21 Mar", "₩655,900", "Nonstop"],
        ["9 Mar", "₩598,000", "1 stop"],
    ];
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(palette.line))
        .overflow_hidden()
        .text_size(px(13.))
        .line_height(px(20.15))
        .child(
            table_row(header, palette, None)
                .rounded_tl(px(9.))
                .rounded_tr(px(9.))
                .bg(rgb(if palette.dark {
                    palette.plate
                } else {
                    palette.canvas
                })),
        )
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(index, row)| table_row(row, palette, Some(index))),
        )
}

fn table_row(cells: [&'static str; 3], palette: Palette, row: Option<usize>) -> Div {
    let widths = [0.2817, 0.3895, 0.3288];
    let line = div()
        .h(px(if row.is_some() { 35.15 } else { 34.15 }))
        .flex()
        .items_center();
    let line = if row.is_some() {
        line.border_t_1().border_color(rgb(palette.line))
    } else {
        line
    };
    line.children(cells.into_iter().enumerate().map(|(column, label)| {
        div()
            .flex_none()
            .w(relative(widths[column]))
            .px(px(10.))
            .font_weight(if row.is_none() || (row == Some(0) && column == 1) {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(if row == Some(2) && column == 2 {
                palette.muted
            } else {
                palette.ink
            }))
            .child(label)
    }))
}
