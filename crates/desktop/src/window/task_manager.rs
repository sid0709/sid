//! The task manager, as Chrome's: a card over the page that lists what Chromium runs for Sid in
//! three tabs (the tabs and extensions, the browser's own processes, all of them), with a search
//! over their names, and for each its memory and processor use, which a press on a column's head
//! puts in order. A row chosen can be ended. Shift+Escape and the tab strip's menu open it.
//!
//! It is drawn as a dialog of its own, in the middle of the page's area (`window/view.rs`),
//! rather than as a panel of the popups (`chrome/popup.rs`), which are drawn from one frame.

mod table;

use std::{collections::HashMap, time::Duration};

use browser_core::Tab;
use design_tokens::{Tokens, radius, text};
use design_ui::{Button, SearchField, Ui};
use engine_cef::Engine;
use gpui::{
    Context, Div, Focusable as _, FontWeight, Global, Stateful, Timer, Window, div, prelude::*, px,
};

use crate::{
    chrome::popup::{Popup, look},
    lively::Palette,
    locale::t,
    task_list::{self, Category, Sort},
};

use super::BrowserWindow;

/// How wide the card is where the page leaves room for it.
const WIDTH: f32 = 620.;

/// What the task manager shows. It is the same in every window, as the list is, and stays as it
/// was left when the task manager is closed, as Chrome's does.
#[derive(Clone, Copy, Default)]
pub(super) struct View {
    pub(super) category: Category,
    pub(super) sort: Option<Sort>,
    /// The task whose row is chosen, which the button at the foot ends.
    pub(super) selected: Option<i64>,
}

impl Global for View {}

impl BrowserWindow {
    pub(crate) fn show_task_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The search is the field a name over a workspace's is typed in too: that name is kept
        // before the field is cleared.
        self.settle_workspace_name(true, cx);
        self.dismiss_popup();
        self.toggle_popup(Popup::TaskManager, window, cx);
        cx.default_global::<View>().selected = None;
        // Chromium measures from the moment it is asked, and a number is there a moment after.
        Engine::watch_tasks();
        // The search is the popups' one field, which another popup may have left words in.
        self.popup_input.update(cx, |input, cx| {
            input.set_placeholder(t("Search tasks"), cx);
            input.set_text(String::new(), cx);
        });
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_secs(1)).await;
                if !matches!(
                    view.update_in(cx, |view, _, cx| {
                        if view.popup != Some(Popup::TaskManager) {
                            return false;
                        }
                        cx.notify();
                        true
                    }),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
    }
}

/// Where the card goes in `area` (left, top, width, height, in the window's points: the page's
/// area, or the window's before the page has one): across the middle, a little way down, and never
/// wider than the area leaves room for. Gives its left edge, its top edge, its width and how tall
/// it may be.
fn placement(area: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (x, y, width, height) = area;
    let card = WIDTH.min(width - 24.).max(320.);
    let left = x + ((width - card) / 2.).max(12.);
    let down = (height * 0.08).clamp(12., 56.);
    (left, y + down, card, (height - down - 16.).max(240.))
}

/// The dialog over the page, with the cutout that lets it show there.
pub(super) fn dialog(
    browser: &BrowserWindow,
    window_size: (f32, f32),
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let area = browser
        .viewport
        .bounds()
        .map_or((0., 0., window_size.0, window_size.1), |page| {
            (
                page.x as f32,
                page.y as f32,
                page.width as f32,
                page.height as f32,
            )
        });
    let (left, top, width, room) = placement(area);
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .child(look::lifted_over_page(
            Popup::TaskManager,
            palette,
            Some(room),
            [
                browser
                    .viewport
                    .capture_overlay(look::corner(Popup::TaskManager) as i32)
                    .into_any_element(),
                card(browser, room, palette, cx).into_any_element(),
            ],
        ))
}

fn card(
    browser: &BrowserWindow,
    room: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let ui = Ui::new(tokens, text::FAMILY);
    let view = cx.try_global::<View>().copied().unwrap_or_default();
    let tasks = Engine::browser_tasks();
    let typed = browser.popup_input.read(cx).text().to_owned();
    let rows = task_list::rows(&tasks, view.category, &typed, view.sort);
    // What is chosen is chosen only while it is listed.
    let chosen = view
        .selected
        .and_then(|id| rows.iter().find(|row| row.task.id == id))
        .map(|row| row.task);
    // The list takes what the card has left under its head, its tabs and its foot.
    let list_room = (room - 190.).clamp(96., 360.);
    // The task of a tab's page is told by its icon, and a double press on it goes to the tab.
    let tabs: HashMap<i64, &Tab> = browser
        .tabs
        .iter()
        .filter_map(|tab| browser.engine.task_of_tab(tab.id).map(|task| (task, tab)))
        .collect();
    let pane = table::Pane {
        view,
        listed: !tasks.is_empty(),
        room: list_room,
        tabs,
        browser,
        ui,
        palette,
    };
    div()
        .id("task-manager")
        .relative()
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(look::corner(Popup::TaskManager)))
        .bg(tokens.card)
        .text_color(tokens.ink)
        .child(heading(palette, cx))
        .child(controls(browser, view.category, !typed.is_empty(), ui, cx))
        .child(table::list(&rows, &pane, cx))
        .child(foot(chosen.map(|task| (task.id, task.can_end)), ui, cx))
}

/// What it is called, and the button that closes it.
fn heading(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .pl(px(20.))
        .pr(px(10.))
        .pt(px(12.))
        .pb(px(6.))
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("Task Manager")),
        )
        .child(
            look::close_button(palette)
                .on_click(cx.listener(|view, _, window, cx| view.close_popup(window, cx))),
        )
}

/// The three tabs, and the search over the names of the tasks.
fn controls(
    browser: &BrowserWindow,
    category: Category,
    searching: bool,
    ui: Ui,
    cx: &Context<BrowserWindow>,
) -> Div {
    let focus = browser.popup_input.read(cx).focus_handle(cx);
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(14.))
        .pb(px(8.))
        .children(
            Category::EVERY
                .into_iter()
                .enumerate()
                .map(|(index, each)| tab(index, each, each == category, ui, cx)),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("task-search")
                .flex_none()
                .w(px(208.))
                // The dialog is drawn after the page, and GPUI paints such a thing without the
                // window's text style, which the editor reads the height of its line from: the
                // text would sit lower than the box it was laid out in, and than the magnifier. The
                // field says its own, as the settings' search does.
                .text_size(text::BODY.size)
                .line_height(text::BODY.line_height)
                .on_click(move |_, window, _| window.focus(&focus))
                .child(SearchField::new(ui, browser.popup_input.clone(), searching)),
        )
}

/// One of the tabs: the one in front is on a faint ground, the others take a wash under the
/// pointer.
fn tab(
    index: usize,
    category: Category,
    chosen: bool,
    ui: Ui,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tk = ui.tk;
    div()
        .id(("task-category", index))
        .flex_none()
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::button(30.))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(ui.medium)
        .whitespace_nowrap()
        .cursor_pointer()
        .when(chosen, |tab| tab.bg(tk.fill_chip).text_color(tk.ink))
        .when(!chosen, |tab| {
            tab.text_color(tk.ink_secondary)
                .hover(move |style| style.bg(tk.hover_ghost))
        })
        .child(category.label())
        .on_click(cx.listener(move |_, _, _, cx| {
            let view = cx.default_global::<View>();
            view.category = category;
            view.selected = None;
            cx.notify();
        }))
}

/// The button that ends the task whose row is chosen: it can be pressed when one is, and it can
/// be ended (the browser's own process cannot).
fn foot(chosen: Option<(i64, bool)>, ui: Ui, cx: &Context<BrowserWindow>) -> Div {
    let endable = chosen.filter(|(_, can_end)| *can_end).map(|(id, _)| id);
    let mut end = Button::new(ui, "end-task", t("End process"))
        .primary()
        .disabled(endable.is_none());
    if let Some(id) = endable {
        end = end.on_click(cx.listener(move |_, _, _, cx| {
            Engine::end_browser_task(id);
            cx.notify();
        }));
    }
    div()
        .flex()
        .items_center()
        .justify_end()
        .px(px(16.))
        .pt(px(10.))
        .pb(px(14.))
        .child(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_sits_across_the_middle_of_the_page_and_fits_a_narrow_one() {
        // A page 1000 wide from x 200, 700 high from y 90.
        let (left, top, width, room) = placement((200., 90., 1000., 700.));
        assert_eq!(width, 620.);
        assert_eq!(left, 200. + (1000. - 620.) / 2.);
        assert_eq!(top, 90. + 56.);
        assert_eq!(room, 700. - 56. - 16.);
        // A narrow page: the card keeps 12 points at each side.
        let (left, _, width, _) = placement((0., 0., 400., 700.));
        assert_eq!(width, 376.);
        assert_eq!(left, 12.);
        // One too narrow for that is not made smaller than 320.
        let (_, _, width, _) = placement((0., 0., 300., 700.));
        assert_eq!(width, 320.);
    }

    #[test]
    fn a_short_page_leaves_the_card_room_for_its_list() {
        let (_, top, _, room) = placement((0., 0., 1000., 200.));
        assert_eq!(top, 16.);
        assert_eq!(room, 240.);
    }
}
