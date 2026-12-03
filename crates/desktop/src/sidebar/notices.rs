mod approval;

use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{Action, components::*, listener};

pub(super) fn asking(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let outline = |glyph, label, detail| {
        palette.card().overflow_hidden().child(
            fold("sid-asking-steps", glyph, label, detail, false, palette)
                .on_click(listener(cx, Action::Scene(super::Scene::Running))),
        )
    };
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(bubble("Book the 14 March nonstop with my saved details.", palette).min_h(px(60.6)))
        .child(outline("steps", "What I did so far", "6 steps"))
        .child(approval::approval(palette))
        .child(approval::question(palette))
}

pub(super) fn problems(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let queued = "5 runs are going. This one starts when one of them ends.";
    div().flex().flex_col().gap(px(14.))
        .child(notice(palette)
            .child(notice_title("key", "Add a model key to start", palette))
            .child(div().text_size(px(13.5)).child("Sid runs on your OpenRouter or OpenAI key."))
            .child(div().rounded(px(12.)).bg(rgb(palette.canvas)).px(px(10.)).py(px(9.))
                .text_size(px(13.)).line_height(px(17.5))
                .child("Waiting: Find the cheapest nonstop flight from Seoul to Lisbon in March"))
            .child(actions("Where keys come from", "Add a key…")))
        .child(notice(palette)
            .child(notice_title("pause", "Stopped at its limit", palette))
            .child(div().text_size(px(12.5)).text_color(rgb(palette.muted)).child("40 of 40 steps · 212 s · $0.0811"))
            .child(div().text_size(px(13.5)).child("The fare list had not loaded yet."))
            .child(actions("I'll finish it", "Keep going")))
        .child(div().flex().flex_col().gap(px(10.))
            .child(div().text_size(px(12.5)).text_color(rgb(palette.mint)).font_weight(FontWeight::SEMIBOLD)
                .child("Done · 64 s · $0.0092"))
            .child(div().text_size(px(14.)).child("It includes a cabin bag, and seats are free."))
            .child(palette.card().flex().flex_col().gap(px(7.)).p(px(12.)).text_size(px(13.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Read from the page · 2 lines"))
                .child("“Cabin bag up to 7 kg included”").child("“Seat selection is free”")
                .child(div().text_size(px(12.)).text_color(rgb(palette.amber)).child("Not found on the page. Check it before you rely on it."))))
        .child(div().flex().flex_col().gap(px(8.))
            .child(div().text_size(px(12.5)).text_color(rgb(palette.muted)).child("Stopped · 41 s"))
            .child(palette.card().overflow_hidden().child(fold("sid-stopped-steps", "steps", "What I did", "5 steps", false, palette)
                .on_click(listener(cx, Action::Scene(super::Scene::Running))))))
        .child(div().rounded(px(14.)).bg(rgb(palette.canvas)).p(px(12.)).text_size(px(13.)).line_height(px(18.)).child(queued))
}

fn notice(palette: Palette) -> Div {
    palette
        .card()
        .p(px(14.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .shadow(palette.address_lift())
}

fn notice_title(glyph: &'static str, title: &'static str, palette: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::BOLD)
        .child(badge(glyph, palette))
        .child(title)
}

fn badge(glyph: &'static str, palette: Palette) -> Div {
    div()
        .size(px(28.))
        .flex_none()
        .rounded(px(8.))
        .bg(rgba((palette.amber << 8) | 0x1f))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(glyph, 15., palette.amber))
}

fn actions(plain: &'static str, accent: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(13.))
        .child(plain)
        .child(primary(accent).px(px(18.)))
}

fn pill(label: &'static str, height: f32, palette: Palette) -> Div {
    div()
        .h(px(height))
        .px(px(12.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(rgb(palette.outline))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

fn primary(label: &'static str) -> Div {
    div()
        .h(px(40.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(ACCENT))
        .text_color(rgb(0xffffff))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}
