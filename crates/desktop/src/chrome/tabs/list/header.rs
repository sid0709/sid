//! The first rows of the sidebar's list, as the canvas draws them: the space's name with the
//! button of its menu, the line that parts the tabs of the day from what is above them with what
//! sorts them, and the row that opens a tab.

use design_tokens::{Fills, radius, rail};
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb,
};

use crate::{
    chrome::{
        name_field::{self, INSET},
        popup::Popup,
        space_ink,
        tabs::list_spaces,
    },
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    toolbar::round_button,
    window::{BrowserWindow, workspace_name::NamePlace},
};

/// The space the tabs belong to: its glyph in its ink, its name, which is typed over when pressed,
/// and the button of the menu that lists the spaces.
pub(super) fn space(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let workspace = browser.tabs.workspace();
    let name = SharedString::from(
        browser
            .workspace_names()
            .nth(workspace)
            .unwrap_or("Main")
            .to_owned(),
    );
    let mark = browser
        .workspace_mark(workspace)
        .element(16., space_ink(workspace, palette.dark));
    let fills = Fills::of(palette.dark);
    // The name stands where the row's text does; its box stands out a little to each side of it.
    let name: AnyElement =
        match name_field::editor(browser, workspace, NamePlace::Header, None, palette, cx) {
            Some(field) => field
                .mx(px(-INSET))
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w_0()
                .flex()
                .child(
                    name_field::pressable(
                        div()
                            .id("space-name")
                            .min_w_0()
                            .mx(px(-INSET))
                            .px(px(INSET))
                            .font_weight(FontWeight::SEMIBOLD),
                        workspace,
                        NamePlace::Header,
                        palette,
                        cx,
                    )
                    .when(browser.popup.is_none(), |name| {
                        name.tooltip(hint(
                            t("Rename"),
                            browser.viewport.overlay_cell(),
                            palette.dark,
                        ))
                    })
                    .child(div().min_w_0().truncate().child(name)),
                )
                .into_any_element(),
        };
    div()
        .id("space-row")
        .h(rail::SPACE_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(rail::ROW_INSET)
        .pr(px(2.))
        .rounded(rail::ROW_RADIUS)
        // A right press on the space lists the spaces, wherever on its row it is.
        .on_mouse_down(gpui::MouseButton::Right, list_spaces(cx))
        .child(
            // The icon is where a row's icon is, in a column 16 wide; its button is bigger than that.
            div()
                .id("space-icon")
                .flex_none()
                .size(px(24.))
                .mx(px(-4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(move |style| style.bg(fills.ghost))
                .child(mark)
                .child(browser.popup_openers.mark(Popup::WorkspaceIcon(workspace)))
                .when(browser.popup.is_none(), |button| {
                    button.tooltip(hint(
                        t("Change Icon"),
                        browser.viewport.overlay_cell(),
                        palette.dark,
                    ))
                })
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.toggle_popup(Popup::WorkspaceIcon(workspace), window, cx)
                })),
        )
        .child(name)
        .child(
            round_button("space-menu", 28., palette, true)
                .child(icon("more", 16., palette.icon))
                .child(browser.popup_openers.mark(Popup::Workspaces))
                .when(browser.popup.is_none(), |button| {
                    button.tooltip(hint(
                        t("Space options"),
                        browser.viewport.overlay_cell(),
                        palette.dark,
                    ))
                })
                .on_click(cx.listener(|view, _, window, cx| {
                    view.toggle_popup(Popup::Workspaces, window, cx)
                })),
        )
}

/// The line under the space's name, with the button that sorts the tabs into groups at its end
/// when the agent can do it.
pub(super) fn divider(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let fills = Fills::of(palette.dark);
    let sortable = browser.uses_ai()
        && browser
            .tabs
            .visible()
            .filter(|tab| !tab.pinned && tab.group.is_none())
            .count()
            > 1;
    div()
        .flex_none()
        .h(px(28.))
        .mt(px(6.))
        .mb(px(2.))
        .pl(px(10.))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(div().flex_1().h(px(1.)).mr(px(4.)).bg(fills.divider))
        .when(sortable, |row| {
            row.child(
                div()
                    .id("tidy-tabs")
                    .flex_none()
                    .h(px(24.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(radius::button(24.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette.muted))
                    .cursor_pointer()
                    .hover(move |style| style.bg(fills.ghost))
                    .child(icon("ui/sparkle", 11., palette.muted))
                    .child(t("Tidy"))
                    .when(browser.popup.is_none(), |button| {
                        button.tooltip(hint(
                            t("Sort today's tabs into groups"),
                            browser.viewport.overlay_cell(),
                            palette.dark,
                        ))
                    })
                    .on_click(
                        cx.listener(|view, _, window, cx| view.group_tabs_with_ai(window, cx)),
                    ),
            )
        })
}

/// The row that opens a tab, with the keys that do it.
pub(super) fn new_tab(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id("rail-new-tab")
        .h(rail::ROW_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(rail::ROW_INSET)
        .pr(px(8.))
        .rounded(rail::ROW_RADIUS)
        .text_color(rgb(palette.muted))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.tab_wash))
        .child(
            div()
                .w(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(icon("plus", 16., palette.muted)),
        )
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::MEDIUM)
                .child(t("New Tab")),
        )
        .child(
            div()
                .flex_none()
                .px(px(6.))
                .rounded(px(6.))
                .text_size(px(12.))
                .line_height(px(18.))
                .bg(fills.tab_wash)
                .child(if cfg!(target_os = "macos") {
                    "⌘T"
                } else {
                    "Ctrl+T"
                }),
        )
        .on_click(cx.listener(|view, _, window, cx| view.request_new_tab(window, cx)))
}
