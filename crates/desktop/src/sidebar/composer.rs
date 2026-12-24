//! The field a task is written in, with the microphone and Send in it (`buttons.rs`) and the files that go with the words
//! over them, and under it one quiet line about how the agent works (`row.rs`).

mod buttons;
mod hints;
mod menus;
mod picker;
mod row;
mod voice;

pub(crate) use hints::tip;
pub(crate) use menus::overlay;
pub(crate) use picker::Picker;

use buttons::{send_button, shown, stop_button, voice_button};
use hints::{model_help, model_warning};
use row::Line;

use std::{cell::Cell, rc::Rc};

use agent_home::files::{Tray, tray};
use browser_core::AgentViewMode;
use design_tokens::{Layer, Tokens, agent, shadow};
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Bounds, ClickEvent, Context, CursorStyle, Div,
    Entity, ExternalPaths, Focusable as _, FontWeight, IntoElement, Pixels, Render, SharedString,
    Stateful, TextRun, Window, canvas, div, prelude::*, px, rgb,
};
use sid_harness::mission::{AskKind, AskState, MissionSnapshot};

use crate::{
    address_bar::{AddressBar, Paste},
    agent_settings::{AgentHub, CatalogModel, Subscription},
    chrome::{KeepsPress, popup::Popup},
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::{
    Sidebar,
    files::{PASTED, says},
    full_participation,
};

/// What the empty field asks for: with no run on, while one is on, and while one waits for an answer in words.
const IDLE: &str = "Ask about this tab, or give a task";
const BUSY: &str = "Tell Sid something while it works";
const ASKED: &str = "Type an answer, or ask something else";
/// The panel as a group of elements: its field shows that files held over the panel go into it.
const PANEL: &str = "sid-panel";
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
    pub(super) fn new(cx: &mut App) -> Self {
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

/// What of the composer is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// The field, beside its words.
    Field,
    Send,
    Stop,
    /// Files are to go with the words.
    Attach,
    /// One of the menus that hang over the line.
    Menu(Popup),
    Voice,
}

/// What the field is drawn from.
struct Field {
    input: AnyElement,
    focused: bool,
    files: Entity<Tray>,
    /// It holds words or files that can be sent.
    ready: bool,
    /// Something is on that can be stopped.
    on: bool,
    /// The chat shows a card for that, which has a Stop.
    card: bool,
    /// Whether the microphone listens; none where there is no dictation.
    listens: Option<bool>,
}

impl Sidebar {
    /// The composer, under a chat that shows a card for the run that is on when `card` says so.
    pub(super) fn composer(
        &self,
        browser: &BrowserWindow,
        card: bool,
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
        let input = self.input.read(cx);
        input.ask_for(
            asks_for(self.run.is_some(), self.missions.snapshot(&self.mission)),
            rgb(palette.tertiary()).into(),
        );
        let ready = is_ready(self.tray.read(cx), input.text());
        let field = Field {
            input: self.input.clone().into_any_element(),
            focused: input.focus_handle(cx).is_focused(window),
            files: self.tray.clone(),
            ready: self.selection.is_none() && ready,
            on: self.has_run(),
            card,
            listens: voice::can_dictate(browser).then(|| self.composer.voice.listens()),
        };
        let name = picker::driving_label(plan, &model, &settings.effort);
        let line = Line {
            part: full_participation(cx),
            held: self.has_run(),
            open: browser.popup,
            anchors: &self.composer.anchors,
            warning: model_warning(described.as_ref(), settings.view),
            model: format!("{name}\n{}", model_help(described.as_ref(), plan)),
        };
        let status = self.composer.voice.status(palette);
        composed(
            field,
            status,
            line,
            palette,
            cx,
            BrowserWindow::press_composer,
        )
    }
}

/// What the microphone does, the field and the line. `act` does what a press is for.
fn composed<V: 'static>(
    field: Field,
    status: Option<Div>,
    line: Line<'_>,
    palette: Palette,
    cx: &Context<V>,
    act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    div()
        .flex_none()
        .px(agent::COMPOSER_PAD_X)
        .pt(agent::COMPOSER_PAD_TOP)
        // The line's buttons are higher than its words, which stand where the canvas has them.
        .pb(agent::COMPOSER_PAD_BOTTOM - row::OVER)
        .flex()
        .flex_col()
        .gap(agent::COMPOSER_GAP - row::OVER)
        .debug_selector(|| "composer".into())
        // Over the field, so that the microphone in it stays under the pointer that pressed it.
        .children(status)
        .child(field.draw(palette, cx, act.clone()))
        .child(line.draw(palette, cx, act))
}

impl Field {
    fn draw<V: 'static>(
        self,
        palette: Palette,
        cx: &Context<V>,
        act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + Clone + 'static,
    ) -> Stateful<Div> {
        let tokens = Tokens::of(palette.dark);
        // The line takes no room; the focus makes it ink, as it does for the fields of Settings.
        let edge = |color| {
            let line = Layer {
                y: 0.,
                blur: 0.,
                spread: 1.,
                color,
            };
            let mut edge = shadow(&[line]);
            edge.extend(shadow(tokens.shadow_field));
            edge
        };
        let line = if self.focused {
            tokens.ink
        } else {
            agent::input_line(palette.dark)
        };
        let over = edge(tokens.link);
        let (stop, send) = shown(self.ready, self.on, self.card);
        let voice = self
            .listens
            .map(|listens| voice_button(palette, listens, cx, act.clone()));
        let press = act.clone();
        let files = tray(&self.files, palette.dark, says, cx);
        let pasted = self.files.clone();
        let row = div()
            .min_h(agent::INPUT_MIN_HEIGHT)
            .flex()
            // The buttons stay at the foot as the field grows with its lines.
            .items_end()
            .child(
                div()
                    .id("sid-composer-field")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .pl(agent::INPUT_PAD_LEFT)
                    // One row stands in the middle of the field, level with the button's middle.
                    .py(px(15.))
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .text_color(tokens.ink)
                    .cursor(CursorStyle::IBeam)
                    .debug_selector(|| "words".into())
                    .tooltip(tip(
                        t("Return sends. Shift+Return starts a new line."),
                        palette,
                    ))
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        press(view, Press::Field, window, cx);
                    }))
                    .child(self.input),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(8.))
                    .pl(px(8.))
                    .pr(agent::INPUT_PAD_OTHER)
                    .pb(px(7.))
                    // The microphone stands left of the last button, which is Send whenever Send is there.
                    .when(stop && send, |row| {
                        row.child(stop_button(palette, cx, act.clone()))
                    })
                    .children(voice)
                    .when(stop && !send, |row| {
                        row.child(stop_button(palette, cx, act.clone()))
                    })
                    .when(send, |row| {
                        row.child(send_button(palette, self.ready, self.on, cx, act))
                    }),
            );
        div()
            .id("sid-composer")
            // The field is pressed for itself; the room round it moves the window.
            .keeps_press()
            .flex()
            .flex_col()
            .rounded(agent::INPUT_RADIUS)
            .bg(tokens.card)
            .shadow(edge(line))
            .group_drag_over::<ExternalPaths>(PANEL, move |style| style.shadow(over.clone()))
            // Files and pictures come in here; words that are pasted go on to the field.
            .capture_action(move |_: &Paste, _, cx| {
                let name = t(PASTED).to_owned();
                if pasted.update(cx, |files, cx| files.paste(name, cx)) {
                    cx.stop_propagation();
                }
            })
            .debug_selector(|| "field".into())
            .children(files.map(|files| div().px(px(10.)).pt(px(10.)).child(files)))
            .child(row)
    }
}

/// Files dropped anywhere on `panel` go with what the person says next. Beside it they are the window's, which opens them
/// (`window/file_drop.rs`).
pub(super) fn takes_files(panel: Div, files: &Entity<Tray>, input: &Entity<AddressBar>) -> Div {
    let (files, input) = (files.clone(), input.clone());
    panel
        .group(PANEL)
        .on_drop(move |dropped: &ExternalPaths, window, cx| {
            let paths = dropped.paths().to_vec();
            files.update(cx, |files, cx| files.take_files(paths, cx));
            window.focus(&input.read(cx).focus_handle(cx));
        })
}

/// Whether the field holds something that can be sent: words, or files alone. The words wait for files that are still being
/// looked at, or on their way with the words before.
pub(super) fn is_ready(files: &Tray, words: &str) -> bool {
    !files.is_busy() && (files.has_files() || !words.trim().is_empty())
}

/// What the empty field asks for: words typed in it begin a run, or go to the one that is on, as the answer to a
/// question of `mission` that words can answer when that is the first one open.
fn asks_for(on: bool, mission: Option<&MissionSnapshot>) -> &'static str {
    let first = mission.and_then(|mission| {
        mission.asks.iter().find(|ask| {
            ask.id.leg == mission.leg && ask.state == AskState::Open && !ask.kind.is_detail()
        })
    });
    t(match first {
        _ if !on => IDLE,
        Some(ask) if ask.kind == AskKind::Reply => ASKED,
        _ => BUSY,
    })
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
    fn press_composer(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Field => window.focus(&self.sidebar.input.read(cx).focus_handle(cx)),
            Press::Send => self.submit_agent(window, cx),
            Press::Stop => self.stop_agent(t("Stopped."), cx),
            Press::Attach => self.sidebar.tray.update(cx, |files, cx| files.choose(cx)),
            Press::Menu(menu) => self.toggle_composer_menu(menu, window, cx),
            Press::Voice => self.toggle_voice(window, cx),
        }
    }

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
pub(super) fn site_name(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str().filter(|host| !host.is_empty())?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

#[cfg(test)]
mod tests;
