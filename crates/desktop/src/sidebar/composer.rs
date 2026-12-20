//! The field a task is written in, with the tab the task goes to over it, and under it how the
//! agent works: how it sees the page, the model that drives, how much it asks, and Send.

mod buttons;
mod hints;
mod menus;
mod picker;
mod voice;

pub(crate) use hints::tip;
pub(crate) use menus::overlay;
pub(crate) use picker::Picker;

use buttons::{send_button, stop_button, tab_chip};
use hints::{model_help, model_warning};

use std::{cell::Cell, rc::Rc};

use browser_core::AgentViewMode;
use design_tokens::{Tokens, agent, radius, shadow};
use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Div, Focusable as _, FontWeight, IntoElement,
    Pixels, Render, SharedString, Stateful, TextRun, Window, canvas, div, prelude::*, px, rgb,
};

use crate::{
    agent_settings::{AgentHub, CatalogModel, Subscription},
    chrome::{KeepsPress, popup::Popup},
    icons::icon,
    lively::{MEDIUM, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::Sidebar;

/// How strongly a control that cannot be pressed shows.
const HELD: f32 = 0.5;
const BLIND: &str = "This model does not read images, and the agent sends it a screenshot every step. Switch to Page, which sends none.";
const ASKS: &str = "Ask first: the agent asks before it agrees, certifies, submits or signs up for you, and remembers a yes for that site.";
const DECIDES: &str = "Auto: you hand the agent every decision; what you write is the only limit.";
const READS: &str = "Read only: the agent reads, scrolls, opens and searches pages, but never clicks, types or sends anything.";
const CHECKS: &str = "Step by step: the agent checks with you before each important step, and every time before it agrees, submits or signs up for you.";

/// What the composer keeps between frames.
pub(super) struct Composer {
    anchors: Anchors,
    pub(super) picker: Picker,
    voice: voice::Voice,
}

impl Composer {
    pub(super) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            anchors: Anchors::default(),
            picker: Picker::new(cx),
            voice: voice::Voice::default(),
        }
    }

    pub(super) fn cancel_voice(&mut self) {
        self.voice.cancel();
    }
}

/// Where the buttons that open the menus were last drawn: each menu hangs over its button.
#[derive(Clone, Default)]
struct Anchors(Rc<Cell<[Option<Bounds<Pixels>>; 3]>>);

impl Anchors {
    fn slot(menu: Popup) -> usize {
        match menu {
            Popup::SidOptions => 0,
            Popup::SidModel => 1,
            _ => 2,
        }
    }

    fn get(&self, menu: Popup) -> Option<Bounds<Pixels>> {
        self.0.get()[Self::slot(menu)]
    }

    /// Records where the button of `menu` is drawn.
    fn mark(&self, menu: Popup) -> impl IntoElement {
        let anchors = self.clone();
        canvas(
            move |bounds, _, _| {
                let mut all = anchors.0.get();
                all[Self::slot(menu)] = Some(bounds);
                anchors.0.set(all);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

/// What the composer draws with.
#[derive(Clone, Copy)]
struct Row {
    palette: Palette,
    /// A run is on: what is picked drives the next one, so it is held.
    locked: bool,
    /// Too narrow for the whole row: the model shows its symbol only, and the asking its short
    /// name.
    compact: bool,
}

impl Sidebar {
    pub(super) fn composer(
        &self,
        browser: &BrowserWindow,
        width: f32,
        palette: Palette,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let hub = cx.global::<AgentHub>();
        let settings = hub.settings();
        let model = settings.driving_model().to_owned();
        let plan = hub.plan();
        // On a plan the model described is the one that runs: a model of another company is not.
        let described = hub
            .catalog()
            .models
            .iter()
            .find(|listed| listed.id == model && plan.is_none_or(|plan| plan.runs(&model)))
            .cloned();
        let locked = self.has_run();
        let voice = voice::can_dictate(browser);
        let name = picker::driving_label(plan, &model, &settings.effort);
        let asking = settings.permission();
        let row = Row {
            palette,
            locked,
            compact: row_width(
                text_width(window, &name, 12., MEDIUM),
                text_width(window, t(asking), 12., MEDIUM),
                locked,
            ) + if voice { 32. } else { 0. }
                > width - COMPOSER_INSET,
        };
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        self.input
            .read(cx)
            .tint_placeholder(rgb(palette.tertiary()).into());
        let tab = self
            .run
            .as_ref()
            .and_then(|run| browser.tabs.iter().find(|tab| tab.id == run.tab))
            .or_else(|| browser.tabs.active());
        let working = self.run.is_some();
        let can_send = self.selection.is_none() && !self.input.read(cx).text().trim().is_empty();
        let warning = model_warning(described.as_ref(), settings.view);
        let controls = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(self.options_button(row, browser.popup, warning, cx))
            .child(self.model_chip(row, name, model_help(described.as_ref(), plan), cx))
            .child(div().flex_1())
            .child(self.autonomy_pill(
                row,
                (settings.read_only, settings.decides, settings.steps),
                cx,
            ))
            .when(locked, |controls| controls.child(stop_button(palette, cx)))
            .when(voice, |controls| {
                controls.child(self.composer.voice.button(palette, cx))
            })
            .child(send_button(palette, can_send, working, cx));
        let tokens = Tokens::of(palette.dark);
        div()
            .flex_none()
            .px(agent::COMPOSER_PAD_X)
            .pt(agent::COMPOSER_PAD_TOP)
            .pb(agent::COMPOSER_PAD_BOTTOM)
            .child(
                div()
                    .id("sid-composer")
                    // The field and its controls are pressed for themselves; the room round the
                    // field moves the window.
                    .keeps_press()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .rounded(px(22.))
                    .bg(tokens.card)
                    // The line is drawn inside the plane, so the padding gives it its room; the
                    // focus makes it ink, as it does for the fields of Settings.
                    .border_1()
                    .border_color(if focused {
                        tokens.ink
                    } else {
                        tokens.hairline_control
                    })
                    .pt(px(9.))
                    .pb(px(9.))
                    .pl(px(13.))
                    .pr(px(9.))
                    .shadow(shadow(tokens.shadow_field))
                    .children(tab.and_then(|tab| tab_chip(browser, tab, working, palette)))
                    .child(
                        div()
                            .id("sid-composer-field")
                            .flex()
                            .px(px(2.))
                            .text_size(px(14.))
                            .line_height(px(18.))
                            .text_color(tokens.ink)
                            .tooltip(tip(
                                t("Return sends. Shift+Return starts a new line."),
                                palette,
                            ))
                            .child(self.input.clone()),
                    )
                    .child(controls)
                    .children(self.composer.voice.status(palette)),
            )
    }

    fn options_button(
        &self,
        row: Row,
        open: Option<Popup>,
        warning: Option<&'static str>,
        cx: &Context<BrowserWindow>,
    ) -> Stateful<Div> {
        let palette = row.palette;
        let tokens = Tokens::of(palette.dark);
        let color = if warning.is_some() {
            palette.amber
        } else {
            palette.icon
        };
        div()
            .id("sid-options")
            .relative()
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .cursor_pointer()
            .hover(move |style| style.bg(tokens.hover_ghost))
            .when(open == Some(Popup::SidOptions), |button| {
                button.bg(tokens.fill_hover)
            })
            .child(self.composer.anchors.mark(Popup::SidOptions))
            .child(icon("sliders", 15., color))
            .tooltip(tip(warning.unwrap_or(t("How I see the page")), palette))
            .on_click(cx.listener(|browser, _, window, cx| {
                browser.toggle_composer_menu(Popup::SidOptions, window, cx)
            }))
    }

    fn model_chip(
        &self,
        row: Row,
        name: String,
        help: String,
        cx: &Context<BrowserWindow>,
    ) -> Stateful<Div> {
        let palette = row.palette;
        let color = if row.locked {
            palette.tertiary()
        } else {
            palette.ink
        };
        div()
            .id("sid-model")
            .relative()
            .h(px(28.))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(5.))
            .pl(px(8.))
            .pr(px(9.))
            .rounded(radius::button(28.))
            .bg(Tokens::of(palette.dark).fill_chip)
            .text_color(rgb(color))
            .when(row.locked, |chip| chip.opacity(HELD))
            .child(self.composer.anchors.mark(Popup::SidModel))
            .child(symbol("cpu", 13., 13.6, color))
            .when(!row.compact, |chip| {
                chip.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(MEDIUM)
                        .child(name),
                )
            })
            .when(!row.locked, |chip| {
                chip.cursor_pointer()
                    .child(chevron(palette))
                    .on_click(cx.listener(|browser, _, window, cx| {
                        browser.toggle_composer_menu(Popup::SidModel, window, cx)
                    }))
            })
            .tooltip(tip(help, palette))
    }

    fn autonomy_pill(
        &self,
        row: Row,
        (read_only, decides, steps): (bool, bool, bool),
        cx: &Context<BrowserWindow>,
    ) -> Stateful<Div> {
        let palette = row.palette;
        let (mark, tone, help) = if read_only {
            ("shield-check-fill", palette.muted, READS)
        } else if decides {
            ("bolt-fill", palette.amber, DECIDES)
        } else if steps {
            ("shield-check-fill", palette.mint(), CHECKS)
        } else {
            ("shield-check-fill", palette.mint(), ASKS)
        };
        let label = match (read_only, decides, steps, row.compact) {
            (true, _, _, true) => t("Read"),
            (true, _, _, false) => t("Read only"),
            (false, true, _, _) => t("Auto"),
            (false, false, true, true) => t("Steps"),
            (false, false, true, false) => t("Step by step"),
            (false, false, false, true) => t("Ask"),
            (false, false, false, false) => t("Ask first"),
        };
        let (tone, ink, line) = if row.locked {
            (palette.tertiary(), palette.tertiary(), palette.line)
        } else {
            (tone, palette.ink, palette.outline)
        };
        div()
            .id("sid-autonomy")
            .relative()
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(5.))
            .pl(px(7.))
            .pr(px(8.))
            .rounded(radius::button(28.))
            .border_1()
            .border_color(rgb(line))
            .bg(Tokens::of(palette.dark).card)
            .text_color(rgb(ink))
            .text_size(px(12.))
            .font_weight(MEDIUM)
            .when(row.locked, |pill| pill.opacity(HELD))
            .child(self.composer.anchors.mark(Popup::SidAutonomy))
            .child(symbol(mark, 13., 11.5, tone))
            .child(label)
            .when(!row.locked, |pill| {
                pill.cursor_pointer()
                    .child(chevron(palette))
                    .on_click(cx.listener(|browser, _, window, cx| {
                        browser.toggle_composer_menu(Popup::SidAutonomy, window, cx)
                    }))
            })
            .tooltip(tip(t(help), palette))
    }
}

/// A symbol in the room the reference gives it, which is not the width of the square it is drawn
/// in. (A margin would say the same, but a chip then measures itself too narrow.)
pub(super) fn symbol(name: &'static str, size: f32, room: f32, color: u32) -> Div {
    div()
        .w(px(room))
        .flex_none()
        .flex()
        .justify_center()
        .child(icon(name, size, color))
}

/// Says a chip opens a menu.
fn chevron(palette: Palette) -> Div {
    symbol("chevron-small", 12., 9., palette.muted)
}

impl BrowserWindow {
    /// Opens a menu of the composer, or shuts it when it is the one open.
    pub(crate) fn toggle_composer_menu(
        &mut self,
        menu: Popup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.popup == Some(menu) {
            self.close_popup(window, cx);
            return;
        }
        self.dismiss_popup();
        self.popup = Some(menu);
        self.engine.focus(false);
        if menu == Popup::SidModel {
            let hub = cx.global::<AgentHub>().clone();
            hub.refresh_catalog(false);
            let listed = hub.catalog().models.len();
            self.sidebar.composer.picker.open(listed, cx);
            window.focus(
                &self
                    .sidebar
                    .composer
                    .picker
                    .search
                    .read(cx)
                    .focus_handle(cx),
            );
        } else {
            window.focus(&self.page_focus);
        }
        cx.notify();
    }
}

/// What a sidebar's width leaves to the controls: the margins and padding round them.
const COMPOSER_INSET: f32 = 58.;

/// The width the controls take with the model's name and the asking's, whole.
fn row_width(model: f32, asking: f32, locked: bool) -> f32 {
    let chevron = if locked { 0. } else { 14. };
    let chip = 8. + 13.6 + 5. + model + chevron + 9.;
    let pill = 8. + 11.5 + 5. + asking + chevron + 9.;
    // The options, the chip, the pill, Send and, while a run is on, Stop, with 4 between
    // each and the space that parts the two sides.
    let (stop, gaps) = if locked { (32., 5.) } else { (0., 4.) };
    28. + chip + pill + stop + 32. + 4. * gaps
}

pub(super) fn text_width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut font = gpui::font(".SystemUIFont");
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(text.to_owned()), px(size), &[run], None)
        .width
        .to_f64() as f32
}

/// "openai/gpt-6-luna" as "gpt-6-luna".
fn short_name(id: &str) -> &str {
    id.split('/').rfind(|part| !part.is_empty()).unwrap_or(id)
}

/// "https://www.example.com/page" as "example.com"; none for a page that is not of the web.
fn site_name(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str().filter(|host| !host.is_empty())?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

#[cfg(test)]
mod tests;
