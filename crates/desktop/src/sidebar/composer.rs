use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{Action, Overlay, Scene, components::*, listener};

pub(super) fn render(
    scene: Scene,
    palette: Palette,
    compact: bool,
    cx: &Context<BrowserWindow>,
) -> Div {
    let in_progress = matches!(scene, Scene::Running | Scene::Asking);
    let placeholder = match scene {
        Scene::Running => "Tell Sid something while it works",
        Scene::Asking => "Answer above, or tell Sid something",
        _ => "Ask Sid to do something on this page",
    };
    let mut input = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .flex_none()
        .w_full()
        .rounded(px(18.))
        .px(px(12.))
        .pt(px(12.))
        .pb(px(10.))
        .border_1()
        .border_color(rgb(palette.outline))
        .bg(rgb(palette.plate))
        .shadow(palette.address_lift());
    if scene == Scene::Empty && !compact {
        input = input.child(div().flex().child(site_chip("G", "google.com.hk", palette)));
    }
    input = input.child(
        div()
            .h(px(22.))
            .pl(px(2.))
            .truncate()
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(rgb(palette.subtle))
            .child(placeholder),
    );
    let mode = if scene == Scene::Empty {
        "Auto"
    } else {
        "Ask first"
    };
    let mode_label = if compact && mode != "Auto" {
        "Ask"
    } else {
        mode
    };
    let config = Chip {
        id: "sid-model",
        glyph: "model",
        label: if compact { "" } else { "Sonnet 5.5" },
        glyph_color: if in_progress {
            palette.subtle
        } else {
            palette.ink
        },
        solid: true,
        enabled: !in_progress,
        palette,
    };
    let mode_chip = Chip {
        id: "sid-mode",
        glyph: if mode == "Auto" { "bolt" } else { "shield" },
        label: mode_label,
        glyph_color: if mode == "Auto" {
            palette.amber
        } else {
            palette.mint
        },
        solid: false,
        enabled: !in_progress,
        palette,
    };
    let chooser = config.render();
    let mode_button = mode_chip.render();
    let mode_button = if in_progress {
        mode_button
    } else {
        mode_button.on_click(listener(cx, Action::Overlay(Overlay::Mode)))
    };
    let chooser = if in_progress {
        chooser
    } else {
        chooser.on_click(listener(cx, Action::Overlay(Overlay::Model)))
    };
    let mut controls = div()
        .h(px(32.))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            glyph_button("sid-page-options", "controls", 28., 15., palette, false)
                .on_click(listener(cx, Action::Overlay(Overlay::PageOptions))),
        )
        .child(chooser)
        .child(div().flex_1())
        .child(mode_button);
    if in_progress {
        controls = controls.child(round_button("stop", palette.ink, palette.surface).ml(px(2.)));
    }
    let send = if scene == Scene::Dark {
        (ACCENT, 0xffffff)
    } else {
        (palette.line, 0x9e9e9e)
    };
    controls = controls.child(round_button("send", send.0, send.1).ml(px(2.)));
    div()
        .px(px(12.))
        .pb(px(12.))
        .flex_none()
        .child(input.child(controls))
}

fn round_button(glyph: &'static str, background: u32, foreground: u32) -> Div {
    div()
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(background))
        .child(icon(glyph, 15., foreground))
}

struct Chip {
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    glyph_color: u32,
    solid: bool,
    enabled: bool,
    palette: Palette,
}

impl Chip {
    fn render(self) -> Stateful<Div> {
        let mut chip = div()
            .id(self.id)
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .rounded(px(14.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if self.enabled {
                self.palette.ink
            } else {
                self.palette.subtle
            }))
            .child(icon(self.glyph, 13., self.glyph_color));
        if !self.label.is_empty() {
            chip = chip.child(self.label);
        }
        if self.solid {
            chip = chip.bg(rgb(self.palette.wash));
        } else {
            chip = chip.border_1().border_color(rgb(self.palette.outline));
        }
        if self.enabled {
            chip = chip
                .child(icon("down", 9., self.palette.muted))
                .hover(|s| s.bg(rgb(self.palette.wash)));
        }
        chip
    }
}

pub(super) fn menu(menu: Overlay, palette: Palette) -> Div {
    let popup = popover(palette)
        .absolute()
        .bottom(px(104.))
        .w(px(276.))
        .p(px(10.))
        .flex()
        .flex_col()
        .gap(px(6.));
    match menu {
        Overlay::PageOptions => popup.left(px(12.))
            .child(label("How I see the page", palette))
            .child(option("Screen", "A screenshot at every step.", palette))
            .child(option("Page", "The page’s own controls, names and states, and no picture.", palette))
            .child(option("Both", "The page’s controls and a picture at every look.", palette))
            .child(rule(palette))
            .child(label("Answers in words", palette))
            .child(option("Auto", "Quick or deep, as the request needs.", palette))
            .child(option("Quick", "The quick model, for a fast reply.", palette))
            .child(option("Deep", "The deep model, for careful thought.", palette)),
        Overlay::Mode => popup.right(px(48.))
            .child(label("When I ask you first", palette))
            .child(option("Ask first", "I check with you before I agree, certify, submit or sign up for you, and remember a yes for that site.", palette))
            .child(option("Auto", "I make every decision. What you write is the only limit.", palette)),
        Overlay::Model => popup.left(px(12.))
            .child(div().h(px(34.)).flex().items_center().gap(px(8.)).px(px(9.)).rounded(px(10.))
                .border_1().border_color(rgb(palette.outline)).text_size(px(13.))
                .text_color(rgb(palette.muted)).child(icon("search", 14., palette.muted)).child("Search models"))
            .child(label("Only models that read images", palette))
            .child(option("Sonnet 5.5", "anthropic/claude-sonnet-5.5", palette))
            .child(option("Opus 5.5", "anthropic/claude-opus-5.5", palette))
            .child(option("Haiku 5.5", "anthropic/claude-haiku-5.5", palette))
            .child(option("GPT-6 Luna", "openai/gpt-6-luna", palette)),
        _ => popup,
    }
}

fn label(text: &'static str, palette: Palette) -> Div {
    div()
        .px(px(6.))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(text)
}

fn option(label: &'static str, detail: &'static str, palette: Palette) -> Div {
    div()
        .px(px(8.))
        .py(px(5.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(palette.muted))
                .child(detail),
        )
}
