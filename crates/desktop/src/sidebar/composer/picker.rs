//! The searchable list of OpenRouter's models under the composer's model chip. A pick drives the
//! next run at once; the list stays open, over what the chosen model reads, writes and costs.

mod details;

use details::{caption, facts, modalities, plan_runs, unlisted};

use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, ClickEvent, Context, Div,
    Entity, IntoElement, SharedString, Stateful, Transformation, UniformListScrollHandle,
    WeakEntity, Window, div, percentage, prelude::*, px, rgb, rgba, uniform_list,
};

use crate::{
    address_bar::AddressBar,
    agent_settings::{AgentHub, CatalogModel, Subscription},
    icons::icon,
    lively::{ACCENT, MEDIUM, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::{Sidebar, symbol, text_width, tip};

const IMAGES_HELP: &str =
    "The agent sends a screenshot every step, so the driving model has to read images.";
const REFRESH_HELP: &str = "Fetch the list from OpenRouter again";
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
/// The row of efforts under the list, on a plan.
const EFFORT_ROW: f32 = 34.;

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
    phrase("Search {} models", &[&listed])
}

/// The models shown for what is typed, and a typed id the list does not have, which is offered
/// as it is (a model added since the list was fetched). On a plan only the models its program runs
/// are listed or offered: the program cannot run another company's.
fn filter(
    models: &[CatalogModel],
    search: &str,
    images_only: bool,
    plan: Option<Subscription>,
) -> (Vec<usize>, Option<String>) {
    let lowered = search.to_lowercase();
    let words: Vec<&str> = lowered.split_whitespace().collect();
    let runs = |id: &str| plan.is_none_or(|plan| plan.runs(id));
    let shown = models
        .iter()
        .enumerate()
        .filter(|(_, model)| {
            runs(&model.id) && (!images_only || model.sees_images()) && model.matches(&words)
        })
        .map(|(index, _)| index)
        .collect();
    let typed = search.trim();
    let offered = typed.contains('/')
        && !typed.contains(' ')
        && runs(typed)
        && !models.iter().any(|model| model.id == typed);
    (shown, offered.then(|| typed.to_owned()))
}

/// How an effort is written for the person.
pub(super) fn effort_label(effort: &str) -> &'static str {
    Subscription::effort_title(effort)
}

/// What the composer's model chip says: the model, and on a plan the one the plan runs and how hard it thinks.
pub(super) fn driving_label(plan: Option<Subscription>, model: &str, effort: &str) -> String {
    let Some(plan) = plan else {
        return super::short_name(model).to_owned();
    };
    let which = if plan.runs(model) {
        super::short_name(model)
    } else {
        plan.standard_title().unwrap_or(plan.program_title())
    };
    format!("{which} · {}", effort_label(plan.effort_or_least(effort)))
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
    let plan = hub.plan();
    let settings = hub.settings();
    let driving = settings.driving_model().to_owned();
    // On a plan, a model of another company is not the one that runs: the plan's standard is, and no row is chosen.
    let chosen = if plan.is_some_and(|plan| !plan.runs(&driving)) {
        String::new()
    } else {
        driving
    };
    let (shown, typed) = filter(
        &catalog.models,
        picker.search.read(cx).text(),
        picker.images_only,
        plan,
    );
    let count = shown.len();
    let failure = catalog.failure.as_ref().map(|failure| {
        if catalog.models.is_empty() {
            phrase("Could not load the models: {}", &[&failure])
        } else {
            phrase("Showing the last list fetched: {}", &[&failure])
        }
    });
    // The search, the choice under it and two lines come first, and the border round them.
    let above = 44.
        + 24.
        + 2.
        + if failure.is_some() { 19. } else { 0. }
        + 2.
        + if plan.is_some() { EFFORT_ROW } else { 0. };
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
                .child(t("Only models that read images"))
                .tooltip(tip(t(IMAGES_HELP), palette))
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
                .child(phrase("{} shown", &[&count])),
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
    let efforts = plan.map(|plan| effort_row(plan, &settings.effort, palette, cx.weak_entity()));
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
        .children(efforts)
        .child(
            div()
                // The detail of another model starts at its top.
                .id(SharedString::from(format!("sid-model-detail-{chosen}")))
                .h(px(detail))
                .flex_none()
                .overflow_y_scroll()
                .child(match (described, plan) {
                    (Some(model), _) => facts(model, plan, palette, window),
                    (None, Some(plan)) if chosen.is_empty() => plan_runs(plan, palette),
                    (None, _) => unlisted(&chosen, palette),
                }),
        )
}

/// The efforts of the plan's program, one of which the driving model is asked to think at: a press keeps it for the next
/// run, as a pick of a model does.
fn effort_row(
    plan: Subscription,
    kept: &str,
    palette: Palette,
    browser: WeakEntity<BrowserWindow>,
) -> Div {
    let current = plan.effort_or_least(kept);
    div()
        .h(px(EFFORT_ROW))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(10.))
        .text_size(px(11.))
        .child(
            div()
                .id("sid-effort-label")
                .mr(px(4.))
                .text_color(rgb(palette.muted))
                .child(Subscription::effort_heading())
                .tooltip(tip(Subscription::effort_help(), palette)),
        )
        .children(plan.efforts().iter().map(|&effort| {
            let browser = browser.clone();
            div()
                .id(SharedString::from(format!("sid-effort-{effort}")))
                .h(px(20.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded_full()
                .cursor_pointer()
                .when(effort == current, |chip| {
                    chip.bg(palette.tint(0.12))
                        .text_color(rgb(ACCENT))
                        .font_weight(MEDIUM)
                })
                .when(effort != current, |chip| {
                    chip.hover(|style| style.bg(rgb(palette.hover())))
                })
                .child(effort_label(effort))
                .on_click(move |_, _, cx| {
                    cx.global::<AgentHub>()
                        .change(|settings| settings.effort = effort.to_owned());
                    let _ = browser.update(cx, |_, cx| cx.notify());
                })
        }))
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
        .tooltip(tip(t(REFRESH_HELP), palette))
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
                .child(phrase("Use “{}” as the model id", &[&id])),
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
mod tests;
