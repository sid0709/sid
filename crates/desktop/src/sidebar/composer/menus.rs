//! The menus that hang over the composer's buttons, drawn over the page: how the agent sees it and
//! answers in words, how much it asks first, and the models.

use browser_core::{AgentSettings, AgentViewMode, AnswerDepth};
use design_tokens::{Tokens, radius, shadow};
use gpui::{
    Context, Div, FontWeight, IntoElement, MouseDownEvent, Stateful, Window, div, prelude::*, px,
    rgb,
};

use crate::{
    agent_settings::AgentHub, chrome::popup::Popup, icons::icon, lively::Palette, locale::t,
    window::BrowserWindow,
};

use super::{model_warning, picker};

const MENU_WIDTH: f32 = 300.;
const PICKER_WIDTH: f32 = 460.;
/// The room between a menu and the button it hangs over.
const TIP: f32 = 6.;
const RADIUS: i32 = 12;
const HELD: &str = "Held while a run is on: it applies to the next one.";

/// The composer's menu that is open, over its button.
pub(crate) fn overlay(
    browser: &BrowserWindow,
    popup: Popup,
    width: f32,
    height: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let anchors = browser.sidebar.composer.anchors.clone();
    let (center, top) = anchors
        .get(popup)
        .map_or((width - 150., height - 50.), |button| {
            (
                button.center().x.to_f64() as f32,
                button.top().to_f64() as f32,
            )
        });
    let menu = if popup == Popup::SidModel {
        PICKER_WIDTH
    } else {
        MENU_WIDTH
    }
    .min(width - 16.);
    let left = (center - menu / 2.).clamp(8., (width - menu - 8.).max(8.));
    let room = (top - TIP - 8.).max(80.);
    let content = match popup {
        Popup::SidOptions => options(browser, palette, cx).into_any_element(),
        Popup::SidAutonomy => autonomy(browser, palette, cx).into_any_element(),
        _ => picker::panel(browser, room, palette, window, cx).into_any_element(),
    };
    let tokens = Tokens::of(palette.dark);
    div()
        .id("sid-composer-menu")
        .absolute()
        .left(px(left))
        .bottom(px(height - top))
        .w(px(menu))
        .pb(px(TIP))
        .occlude()
        .font_family(design_tokens::text::FAMILY)
        .text_color(tokens.ink)
        .on_mouse_down_out(
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                // A press on the button that opened it shuts it there.
                let on_button = anchors
                    .get(popup)
                    .is_some_and(|button| button.contains(&event.position));
                if view.popup == Some(popup) && !on_button {
                    view.close_popup(window, cx);
                }
            }),
        )
        .child(
            div()
                .id("sid-composer-plate")
                .relative()
                .max_h(px(room))
                .overflow_y_scroll()
                .rounded(radius::FIELD)
                .border_1()
                .border_color(tokens.overlay_edge)
                .bg(tokens.card)
                .shadow(shadow(tokens.shadow_pop))
                // The cut takes in the border, which would otherwise be under the page: it is the
                // line at the card's edge there (`look::page_edge`).
                .child(
                    div()
                        .absolute()
                        .top(px(-1.))
                        .left(px(-1.))
                        .right(px(-1.))
                        .bottom(px(-1.))
                        .child(
                            browser
                                .viewport
                                .capture_overlay(RADIUS, &shadow(tokens.shadow_pop)),
                        ),
                )
                .child(content),
        )
}

/// How the model sees the page, and which model answers in words when there is no page.
fn options(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let hub = cx.global::<AgentHub>();
    let settings = hub.settings();
    let model = settings.driving_model();
    let plan = hub.plan();
    let described = hub
        .catalog()
        .models
        .iter()
        .find(|listed| listed.id == model && plan.is_none_or(|plan| plan.runs(model)))
        .cloned();
    let locked = browser.sidebar.has_run();
    let mut menu = body().child(title(t("How I see the page"), palette));
    for (index, (mode, _, name)) in AgentViewMode::OPTIONS.into_iter().enumerate() {
        let (was, text) = match mode {
            AgentViewMode::Image => (t("Image"), t("A screenshot at every step.")),
            AgentViewMode::Dom => (
                t("DOM"),
                t("The page's own controls, names and states, and no picture at all."),
            ),
            // Broken as the reference breaks it, which leaves no word alone on the last line.
            AgentViewMode::Hybrid => (
                t("Hybrid"),
                t("The page's controls and a picture at\nevery look."),
            ),
        };
        let choice = Choice {
            id: ("sid-view", index),
            name: t(name),
            was,
            text,
            picked: settings.view == mode,
            locked,
        };
        menu = menu.child(choice.row(palette, cx, move |settings| settings.view = mode));
    }
    menu = menu.child(title(t("Answers in words"), palette));
    for (index, (depth, _, name)) in AnswerDepth::OPTIONS.into_iter().enumerate() {
        let text = match depth {
            AnswerDepth::Auto => t("Quick or deep, as the request needs."),
            AnswerDepth::Quick => t("The quick model, for a fast reply."),
            AnswerDepth::Deep => t("The deep model, for careful thought."),
        };
        let choice = Choice {
            id: ("sid-depth", index),
            name: t(name),
            was: "",
            text,
            picked: settings.depth == depth,
            locked,
        };
        menu = menu.child(choice.row(palette, cx, move |settings| settings.depth = depth));
    }
    menu.when_some(
        model_warning(described.as_ref(), settings.view),
        |menu, warning| {
            menu.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .px(px(8.))
                    .pt(px(4.))
                    .child(
                        div()
                            .pt(px(1.))
                            .child(icon("warning-fill", 11., palette.amber)),
                    )
                    .child(caption(warning, palette).flex_1().min_w_0()),
            )
        },
    )
    .when(locked, |menu| menu.child(held(palette)))
}

/// How much a run decides for the person.
fn autonomy(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let settings = cx.global::<AgentHub>().settings();
    let (read_only, decides, steps) = (settings.read_only, settings.decides, settings.steps);
    let locked = browser.sidebar.has_run();
    let reads = Choice {
        id: ("sid-asks", 2),
        name: t("Read only"),
        was: "",
        text: t(
            "I read, scroll, open and search pages for you, but never click, type or send anything.",
        ),
        picked: read_only,
        locked,
    };
    let asks = Choice {
        id: ("sid-asks", 0),
        name: t("Ask first"),
        was: "",
        text: t(
            "I check with you before I agree, certify, submit or sign up for you, and remember a yes for that site.",
        ),
        picked: !read_only && !decides && !steps,
        locked,
    };
    let checks = Choice {
        id: ("sid-asks", 3),
        name: t("Step by step"),
        was: "",
        text: t(
            "I check with you before each important step, and every time before I agree, submit or sign up for you.",
        ),
        picked: !read_only && !decides && steps,
        locked,
    };
    let auto = Choice {
        id: ("sid-asks", 1),
        name: t("Auto"),
        was: "",
        text: t("I make every decision. What you write is the only limit."),
        picked: !read_only && decides,
        locked,
    };
    body()
        .child(title(t("When I ask you first"), palette))
        .child(reads.row(palette, cx, |settings| {
            settings.read_only = true;
            settings.decides = false;
            settings.steps = false;
        }))
        .child(checks.row(palette, cx, |settings| {
            settings.read_only = false;
            settings.decides = false;
            settings.steps = true;
        }))
        .child(asks.row(palette, cx, |settings| {
            settings.read_only = false;
            settings.decides = false;
            settings.steps = false;
        }))
        .child(auto.row(palette, cx, |settings| {
            settings.read_only = false;
            settings.decides = true;
            settings.steps = false;
        }))
        .when(locked, |menu| menu.child(held(palette)))
}

fn body() -> Div {
    div().p(px(4.)).flex().flex_col().gap(px(2.))
}

fn title(text: &'static str, palette: Palette) -> Div {
    div()
        .pt(px(6.))
        .px(px(8.))
        .pb(px(4.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(text)
}

fn caption(text: &'static str, palette: Palette) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(rgb(palette.muted))
        .child(text)
}

fn held(palette: Palette) -> Div {
    caption(t(HELD), palette).px(px(8.)).pt(px(4.))
}

/// One answer of a menu: a mark, what it is called (and what it was called before, small), and
/// what it does. The one in force is tinted.
struct Choice {
    id: (&'static str, usize),
    name: &'static str,
    was: &'static str,
    text: &'static str,
    picked: bool,
    locked: bool,
}

impl Choice {
    fn row(
        self,
        palette: Palette,
        cx: &Context<BrowserWindow>,
        change: impl Fn(&mut AgentSettings) + 'static,
    ) -> Stateful<Div> {
        let locked = self.locked;
        div()
            .id(self.id)
            .flex()
            .items_start()
            .gap(px(9.))
            .px(px(8.))
            .py(px(7.))
            .rounded(radius::ROW)
            .when(self.picked, |row| {
                row.bg(Tokens::of(palette.dark).fill_chip)
            })
            .child(div().pt(px(2.)).child(radio(self.picked, palette)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.name),
                            )
                            .when(!self.was.is_empty(), |line| {
                                line.child(
                                    div()
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .text_color(rgb(palette.tertiary()))
                                        .child(self.was),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(rgb(palette.muted))
                            .child(self.text),
                    ),
            )
            .map(|row| {
                if locked {
                    row.opacity(0.5)
                } else {
                    row.cursor_pointer()
                        .hover(move |style| style.bg(Tokens::of(palette.dark).hover_ghost))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            cx.global::<AgentHub>().change(&change);
                            view.close_popup(window, cx);
                        }))
                }
            })
    }
}

fn radio(picked: bool, palette: Palette) -> Div {
    let mark = div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full();
    let tokens = Tokens::of(palette.dark);
    if picked {
        mark.bg(tokens.primary)
            .child(div().size(px(5.5)).rounded_full().bg(tokens.on_primary))
    } else {
        mark.border(px(1.5)).border_color(tokens.hairline_strong)
    }
}
