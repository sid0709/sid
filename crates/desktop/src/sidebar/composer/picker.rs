//! The searchable list of OpenRouter's models under the composer's model chip. A pick drives the
//! next run at once; the list stays open, over what the chosen model reads, writes and costs.

use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, ClickEvent, Context, Div,
    Entity, FontWeight, IntoElement, SharedString, Stateful, Transformation,
    UniformListScrollHandle, WeakEntity, Window, div, percentage, prelude::*, px, rgb, rgba,
    uniform_list,
};

use crate::{
    address_bar::AddressBar,
    agent_settings::{AgentHub, CatalogModel},
    icons::icon,
    lively::{ACCENT, MEDIUM, Palette},
    window::BrowserWindow,
};

use super::{Sidebar, symbol, text_width, tip};

const IMAGES_HELP: &str =
    "The agent sends a screenshot every step, so the driving model has to read images.";
const REFRESH_HELP: &str = "Fetch the list from OpenRouter again";
const UNLISTED: &str = "Not in OpenRouter's list as loaded, so nothing is known about it. It is passed to OpenRouter as typed.";
const BLIND: &str =
    "This model does not read images, and the agent sends it a screenshot every step.";
const ROW: f32 = 43.;
const TYPED_ROW: f32 = 24.;
/// Where the line under the typed id's offer starts: where its words do.
const AFTER_TYPED: f32 = 30.;
/// The blue the typed id's keyboard is drawn in, as the Mac's own lists draw it.
const SYSTEM_BLUE: u32 = 0x007aff;
const LIST: f32 = 240.;
const DETAIL: f32 = 280.;

pub(crate) struct Picker {
    pub(crate) search: Entity<AddressBar>,
    images_only: bool,
    list: UniformListScrollHandle,
    /// What was last typed in the search, so that the list starts again when it changes.
    searched: String,
}

impl Picker {
    pub(super) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            search: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", placeholder(0)).placeholder_strength(0.576)
            }),
            images_only: false,
            list: UniformListScrollHandle::new(),
            searched: String::new(),
        }
    }

    /// The list as it opens: nothing searched, every model, from its top.
    pub(super) fn open(&mut self, listed: usize, cx: &mut Context<BrowserWindow>) {
        self.search.update(cx, |search, cx| {
            search.set_placeholder(placeholder(listed), cx);
            search.set_text("", cx);
        });
        self.images_only = false;
        self.searched.clear();
        self.list = UniformListScrollHandle::new();
    }

    pub(crate) fn listed(&self, listed: usize, cx: &mut Context<BrowserWindow>) {
        self.search.update(cx, |search, cx| {
            search.set_placeholder(placeholder(listed), cx)
        });
    }

    pub(crate) fn searched(&mut self, cx: &App) {
        let text = self.search.read(cx).text();
        if text != self.searched {
            self.searched = text.to_owned();
            self.list = UniformListScrollHandle::new();
        }
    }
}

fn placeholder(listed: usize) -> String {
    format!("Search {listed} models")
}

/// The models shown for what is typed, and a typed id the list does not have, which is offered
/// as it is (a model added since the list was fetched).
fn filter(
    models: &[CatalogModel],
    search: &str,
    images_only: bool,
) -> (Vec<usize>, Option<String>) {
    let lowered = search.to_lowercase();
    let words: Vec<&str> = lowered.split_whitespace().collect();
    let shown = models
        .iter()
        .enumerate()
        .filter(|(_, model)| (!images_only || model.sees_images()) && model.matches(&words))
        .map(|(index, _)| index)
        .collect();
    let typed = search.trim();
    let offered = typed.contains('/')
        && !typed.contains(' ')
        && !models.iter().any(|model| model.id == typed);
    (shown, offered.then(|| typed.to_owned()))
}

/// The heights of the list and of the detail under it, in the room they are left.
fn heights(room: f32) -> (f32, f32) {
    if room >= LIST + DETAIL {
        (LIST, DETAIL)
    } else {
        let list = (room * LIST / (LIST + DETAIL)).max(ROW * 2.);
        (list, (room - list).max(60.))
    }
}

pub(super) fn panel(
    browser: &BrowserWindow,
    room: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let picker = &browser.sidebar.composer.picker;
    let hub = cx.global::<AgentHub>();
    let catalog = hub.catalog();
    let chosen = hub.settings().driving_model().to_owned();
    let (shown, typed) = filter(
        &catalog.models,
        picker.search.read(cx).text(),
        picker.images_only,
    );
    let count = shown.len();
    let failure = catalog.failure.as_ref().map(|failure| {
        if catalog.models.is_empty() {
            format!("Could not load the models: {failure}")
        } else {
            format!("Showing the last list fetched: {failure}")
        }
    });
    // The search, the choice under it and two lines come first, and the border round them.
    let above = 44. + 24. + 2. + if failure.is_some() { 19. } else { 0. } + 2.;
    let (list, detail) = heights(room - above);
    let search = div()
        .h(px(44.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .child(symbol("search-field", 17., 15.5, palette.muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(16.))
                .child(picker.search.clone()),
        )
        .child(if catalog.loading {
            spinner(palette).into_any_element()
        } else {
            refresh(palette).into_any_element()
        });
    let tools = div()
        .h(px(24.))
        .flex_none()
        .flex()
        .items_start()
        .justify_between()
        .px(px(10.))
        .text_size(px(10.))
        .line_height(px(13.))
        .child(
            div()
                .id("sid-models-images")
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .child(check(picker.images_only, palette))
                .child("Only models that read images")
                .tooltip(tip(IMAGES_HELP, palette))
                .on_click(cx.listener(|view, _, _, cx| {
                    let picker = &mut view.sidebar.composer.picker;
                    picker.images_only = !picker.images_only;
                    picker.list = UniformListScrollHandle::new();
                    cx.notify();
                })),
        )
        .child(
            div()
                .h(px(18.))
                .flex()
                .items_center()
                .text_color(rgb(palette.muted))
                .child(format!("{count} shown")),
        );
    let browser_entity = cx.weak_entity();
    let list = match typed {
        Some(typed) => typed_list(
            &typed,
            &catalog.models,
            &shown,
            &chosen,
            list,
            browser_entity,
            palette,
        ),
        None => {
            let models = catalog.models.clone();
            let rows = Rc::new(shown);
            let picked = chosen.clone();
            uniform_list("sid-models", rows.len(), move |range, _, _| {
                range
                    .map(|index| {
                        let model = &models[rows[index]];
                        let separator = (index > 0).then_some(8.);
                        model_row(model, model.id == picked, separator, palette)
                            .on_click(pick(model.id.clone(), browser_entity.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .h(px(list))
            .flex_none()
            .track_scroll(picker.list.clone())
            .into_any_element()
        }
    };
    let described = catalog.models.iter().find(|model| model.id == chosen);
    div()
        .flex()
        .flex_col()
        .child(search)
        .child(tools)
        .children(failure.map(|failure| {
            div()
                .flex_none()
                .px(px(10.))
                .pb(px(6.))
                .text_size(px(10.))
                .line_height(px(13.))
                .text_color(rgb(palette.amber))
                .child(failure)
        }))
        .child(line(palette))
        .child(list)
        .child(line(palette))
        .child(
            div()
                // The detail of another model starts at its top.
                .id(SharedString::from(format!("sid-model-detail-{chosen}")))
                .h(px(detail))
                .flex_none()
                .overflow_y_scroll()
                .child(match described {
                    Some(model) => facts(model, palette, window),
                    None => unlisted(&chosen, palette),
                }),
        )
}

fn pick(
    id: String,
    browser: WeakEntity<BrowserWindow>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| {
        cx.global::<AgentHub>()
            .change(|settings| settings.driving.clone_from(&id));
        let _ = browser.update(cx, |_, cx| cx.notify());
    }
}

fn line(palette: Palette) -> Div {
    div().h(px(1.)).flex_none().bg(rgb(palette.hairline()))
}

fn spinner(palette: Palette) -> Div {
    div()
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(icon("spinner", 16., palette.muted).with_animation(
            "sid-models-spinner",
            Animation::new(Duration::from_millis(800)).repeat(),
            |spinner, t| spinner.with_transformation(Transformation::rotate(percentage(t))),
        ))
}

fn refresh(palette: Palette) -> Stateful<Div> {
    div()
        .id("sid-models-refresh")
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(palette.hover())))
        .child(icon("refresh-list", 18., palette.muted))
        .tooltip(tip(REFRESH_HELP, palette))
        .on_click(|_, _, cx| cx.global::<AgentHub>().refresh_catalog(true))
}

fn check(on: bool, palette: Palette) -> Div {
    let mark = div()
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.));
    if on {
        mark.bg(rgb(ACCENT)).child(icon("check", 20., 0xffffff))
    } else {
        mark.bg(rgb(palette.surface))
            .border(px(1.5))
            .border_color(rgb(palette.control_line()))
    }
}

/// The list while an id is typed that it does not have: the offer to use it, which is shorter
/// than a model's row, over the models that match.
fn typed_list(
    typed: &str,
    models: &[CatalogModel],
    shown: &[usize],
    chosen: &str,
    height: f32,
    browser: WeakEntity<BrowserWindow>,
    palette: Palette,
) -> AnyElement {
    let offer = typed_row(typed).on_click(pick(typed.to_owned(), browser.clone()));
    let rows = shown.iter().enumerate().map(|(index, &at)| {
        let model = &models[at];
        let separator = if index == 0 { AFTER_TYPED } else { 8. };
        model_row(model, model.id == chosen, Some(separator), palette)
            .on_click(pick(model.id.clone(), browser.clone()))
    });
    div()
        // Another id starts the list at its top.
        .id(SharedString::from(format!("sid-models-typed-{typed}")))
        .h(px(height))
        .flex_none()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .child(offer)
        .children(rows)
        .into_any_element()
}

fn typed_row(id: &str) -> Stateful<Div> {
    div()
        .id("sid-model-typed")
        .h(px(TYPED_ROW))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pt(px(4.5))
        .pb(px(3.5))
        .pl(px(8.))
        .pr(px(10.))
        .text_size(px(13.))
        .line_height(px(16.))
        .child(
            symbol("keyboard", 24., 16., SYSTEM_BLUE)
                .h(px(10.))
                .items_center(),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(format!("Use \u{201c}{id}\u{201d} as the model id")),
        )
}

/// One model of the list, with the line that parts it from the row above, from `separator` on.
fn model_row(
    model: &CatalogModel,
    chosen: bool,
    separator: Option<f32>,
    palette: Palette,
) -> Stateful<Div> {
    let line = if palette.dark {
        rgba(0xffffff1f)
    } else {
        rgba(0x0000001a)
    };
    div()
        .id(SharedString::from(model.id.clone()))
        .relative()
        .h(px(ROW))
        .w_full()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(16.))
        .pt(px(6.))
        .pl(px(8.))
        .pr(px(10.))
        .when(chosen, |row| row.bg(palette.tint(0.12)))
        .when_some(separator, |row, from| {
            row.child(
                div()
                    .absolute()
                    .top(px(-1.))
                    .left(px(from))
                    .right_0()
                    .h(px(1.))
                    .bg(line),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .child(model.name.clone()),
                )
                .child(caption(model.id.clone(), palette).truncate()),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(270.))
                .pt(px(4.))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.))
                .child(modalities(&model.inputs, palette))
                .child(
                    caption(model.short_price.clone(), palette)
                        .max_w_full()
                        .truncate()
                        .font_weight(MEDIUM),
                ),
        )
}

/// Small symbols for what a model reads, each in the room its Mac symbol takes.
fn modalities(inputs: &[String], palette: Palette) -> Div {
    let kinds = [
        ("text", "textformat", 12.),
        ("image", "photo", 12.),
        ("file", "doc-blank", 8.5),
        ("audio", "waveform", 11.),
        ("video", "film", 11.),
    ];
    div().h(px(12.)).flex().items_center().gap(px(5.)).children(
        kinds
            .into_iter()
            .filter(|(kind, ..)| inputs.iter().any(|input| input == kind))
            .map(|(_, symbol, width)| {
                div()
                    .w(px(width))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(symbol, 15., palette.muted))
            }),
    )
}

/// Everything known about one model: what it reads and writes, its size, and each price.
fn facts(model: &CatalogModel, palette: Palette, window: &Window) -> Div {
    let yes = |on: bool| if on { "yes" } else { "no" };
    let inputs = model.inputs.join(", ");
    let outputs = model.outputs.join(", ");
    let rows = [
        ("Reads", inputs.as_str()),
        ("Writes", outputs.as_str()),
        ("Context", model.context.as_str()),
        ("Max output", model.max_output.as_str()),
        ("Reasoning", model.reasoning.as_str()),
        ("Tools", yes(model.tools)),
        ("JSON output", yes(model.json)),
    ];
    let priced = |prices: &[(&'static str, String)]| {
        let rows: Vec<_> = prices
            .iter()
            .map(|(label, price)| (*label, price.as_str()))
            .collect();
        grid(&rows, palette, window)
    };
    let mut detail = detail()
        .child(headline(&model.name, &model.id, 2., palette))
        .when(!model.sees_images(), |detail| {
            detail.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(icon("warning", 11., palette.amber))
                    .child(
                        caption(BLIND, palette)
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette.amber)),
                    ),
            )
        })
        .child(grid(&rows, palette, window))
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::BOLD)
                .child("Price"),
        )
        .child(priced(&model.prices));
    for (threshold, prices) in &model.tiers {
        detail = detail
            .child(caption(threshold.clone(), palette).font_weight(FontWeight::BOLD))
            .child(priced(prices));
    }
    detail.when(!model.summary.is_empty(), |detail| {
        detail.child(caption(model.summary.clone(), palette))
    })
}

fn unlisted(id: &str, palette: Palette) -> Div {
    detail().child(headline(id, UNLISTED, 4., palette))
}

fn detail() -> Div {
    div().flex().flex_col().gap(px(10.)).p(px(12.))
}

fn headline(name: &str, under: &str, gap: f32, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::BOLD)
                .child(name.to_owned()),
        )
        .child(caption(under.to_owned(), palette))
}

fn caption(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(px(10.))
        .line_height(px(13.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

/// Labels and values, the values in line after the widest label.
fn grid(rows: &[(&str, &str)], palette: Palette, window: &Window) -> Div {
    let column = rows
        .iter()
        .map(|(label, _)| text_width(window, label, 10., FontWeight::NORMAL))
        .fold(0., f32::max)
        .ceil();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_size(px(10.))
        .line_height(px(13.))
        .children(rows.iter().map(|(label, value)| {
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(column))
                        .flex_none()
                        .text_color(rgb(palette.muted))
                        .child(label.to_string()),
                )
                .child(div().flex_1().min_w_0().child(value.to_string()))
        }))
}

impl Sidebar {
    /// The field the composer's model list is searched in.
    pub(crate) fn model_search(&self) -> &Entity<AddressBar> {
        &self.composer.picker.search
    }

    pub(crate) fn model_searched(&mut self, cx: &App) {
        self.composer.picker.searched(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, name: &str, images: bool) -> CatalogModel {
        CatalogModel {
            id: id.into(),
            name: name.into(),
            inputs: if images {
                vec!["text".into(), "image".into()]
            } else {
                vec!["text".into()]
            },
            ..CatalogModel::default()
        }
    }

    #[test]
    fn the_list_is_searched_by_every_word_and_offers_a_typed_id() {
        let models = [
            model("openai/gpt-6-luna", "OpenAI: GPT-6 Luna", true),
            model("text/only", "Words Alone", false),
        ];
        assert_eq!(filter(&models, "", false), (vec![0, 1], None));
        assert_eq!(filter(&models, "", true), (vec![0], None));
        assert_eq!(filter(&models, "luna openai", false), (vec![0], None));
        assert_eq!(filter(&models, " text/only ", false), (vec![1], None));
        assert_eq!(
            filter(&models, "new/model", false),
            (Vec::new(), Some("new/model".into()))
        );
        assert_eq!(filter(&models, "new model", false), (Vec::new(), None));
    }

    #[test]
    fn a_short_window_shrinks_the_list_and_the_detail_together() {
        assert_eq!(heights(600.), (LIST, DETAIL));
        let (list, detail) = heights(300.);
        assert!(list < LIST && detail < DETAIL);
        assert!((list + detail - 300.).abs() < 0.01);
    }
}
