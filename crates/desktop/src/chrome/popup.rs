mod bookmark_editor;
mod context;
pub(crate) mod folder_dialog;
mod lasso;
mod menus;
mod openers;
mod site;
mod task_manager;
use bookmark_editor::bookmark_editor;
pub(crate) mod native;
pub(crate) mod toolbar;

pub(crate) use openers::Openers;
pub(crate) use site::SitePage;

use std::time::Duration;

use browser_core::TabId;
use gpui::{
    Animation, AnimationExt as _, Context, Div, ElementId, FontWeight, SharedString, Stateful, div,
    prelude::*, px, rgb,
};

use crate::{icons::icon, lively::Palette, toolbar::round_button, window::BrowserWindow};

use super::bookmarks;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Popup {
    More,
    ReadingList,
    /// The tabs with media, to play, pause or go to.
    Media,
    TranslateLanguages,
    SplitPicker(TabId),
    Page,
    Share,
    Address,
    StartPage,
    TabBar,
    BookmarkBar,
    TabSearch,
    /// The groups of tabs: those open here, and those saved to open again.
    TabGroups,
    SearchSuggestions,
    LassoActions,
    AddBookmark,
    EditBookmark(usize, Option<usize>),
    NewBookmark(Option<usize>),
    BookmarkTabs,
    NameWindow,
    TaskManager,
    Site,
    Shields,
    Proxy,
    Extensions,
    /// The downloads of the last day, under the toolbar's download button (Chrome's bubble).
    Downloads,
    Profile,
    Tab(TabId),
    /// The menu of an extension of the puzzle piece's menu (its ⋮), by its place in the list.
    ExtensionMenu(usize),
    Workspaces,
    Bookmarks,
    History,
    Folder(usize),
    BookmarkItem(usize, Option<usize>),
    MoveBookmark(usize, Option<usize>),
    RenameBookmark(usize, Option<usize>),
    /// Makes a bookmark folder: inside the top-level folder at this index, or at the top.
    AddFolder(Option<usize>),
    AddFavorite,
    AddWorkspace,
    /// Renames the workspace at this place in the list.
    RenameWorkspace(usize),
    GroupTab(TabId),
    /// Renames the group the tab is in.
    RenameGroup(TabId),
    /// The menu of the group the tab is in, from the group's label in the strip of tabs.
    GroupMenu(TabId),
    AddShortcut,
    /// The pages back or forward of the tab's page, from a long press or right click on Back
    /// or Forward.
    NavigationHistory(TabId),
    /// The menus that hang from the agent panel's composer.
    SidOptions,
    SidAutonomy,
    SidModel,
}

impl Popup {
    pub(crate) fn composer(self) -> bool {
        matches!(self, Self::SidOptions | Self::SidAutonomy | Self::SidModel)
    }

    pub(crate) fn toolbar_menu(self) -> bool {
        matches!(
            self,
            Self::More
                | Self::Profile
                | Self::Shields
                | Self::Proxy
                | Self::Extensions
                | Self::Downloads
                | Self::ReadingList
                | Self::Media
                | Self::TranslateLanguages
                | Self::SplitPicker(_)
        )
    }

    /// The panels the sidebar draws itself, in its flyout when it is collapsed.
    pub(crate) fn in_rail(self) -> bool {
        matches!(
            self,
            Self::Workspaces
                | Self::Bookmarks
                | Self::History
                | Self::AddFavorite
                | Self::AddWorkspace
                | Self::RenameWorkspace(_)
                | Self::GroupTab(_)
                | Self::RenameGroup(_)
                | Self::TabSearch
                | Self::TabGroups
        )
    }

    /// The in-sidebar panels that open from the controls at the top of the sidebar, and so hang
    /// from them; the others open from the footer and sit above it.
    pub(crate) fn hangs_from_top(self) -> bool {
        matches!(self, Self::TabSearch | Self::TabGroups)
    }

    /// The panels of the sidebar that close when the window is pressed anywhere outside them,
    /// which the others, with a button of their own to close them, do not yet.
    pub(crate) fn closes_on_outside_press(self) -> bool {
        matches!(
            self,
            Self::Workspaces | Self::AddWorkspace | Self::RenameWorkspace(_)
        )
    }

    pub(crate) fn at_pointer(self) -> bool {
        matches!(
            self,
            Self::Page
                | Self::Share
                | Self::LassoActions
                | Self::Address
                | Self::StartPage
                | Self::Tab(_)
                | Self::GroupMenu(_)
                | Self::TabBar
                | Self::BookmarkBar
                | Self::BookmarkItem(..)
                | Self::NavigationHistory(_)
                | Self::ExtensionMenu(_)
        )
    }
}

pub(crate) fn panel(
    browser: &BrowserWindow,
    popup: Popup,
    palette: Palette,
    context_window: Option<&gpui::Window>,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let content = context_window
        .filter(|_| popup.at_pointer())
        .and_then(|window| native::render(browser, popup, palette, window, cx))
        .unwrap_or_else(|| match popup {
            Popup::More => toolbar::browser_menu(browser, palette, cx),
            Popup::ReadingList => toolbar::reading_list(browser, palette, cx),
            Popup::Media => toolbar::media(browser, palette, cx),
            Popup::TranslateLanguages => toolbar::language_picker(palette, cx),
            Popup::SplitPicker(id) => toolbar::split_picker(browser, id, palette, cx),
            Popup::Page
            | Popup::Share
            | Popup::Address
            | Popup::StartPage
            | Popup::TabBar
            | Popup::BookmarkBar
            | Popup::Tab(_)
            | Popup::GroupMenu(_)
            | Popup::BookmarkItem(..)
            | Popup::NavigationHistory(_)
            | Popup::ExtensionMenu(_)
            | Popup::SidOptions
            | Popup::SidAutonomy
            | Popup::SidModel => div(),
            Popup::TabSearch => context::tab_search(browser, palette, cx),
            Popup::TabGroups => menus::tab_groups(browser, palette, cx),
            Popup::SearchSuggestions => toolbar::suggestions(browser, palette, cx),
            Popup::LassoActions => lasso::panel(browser, palette, cx),
            Popup::NewBookmark(_) => bookmark_editor(browser, "New Bookmark", palette, cx),
            Popup::EditBookmark(..) => bookmark_editor(browser, "Edit Bookmark", palette, cx),
            Popup::BookmarkTabs => {
                input(browser, "Bookmark All Tabs", "Create Folder", palette, cx)
            }
            Popup::NameWindow => input(browser, "Name Window", "Save", palette, cx),
            Popup::TaskManager => task_manager::panel(palette, cx),
            Popup::AddBookmark => input(browser, "New Bookmark", "Add Address", palette, cx),
            Popup::Site => site::panel(browser, palette, cx),
            Popup::Shields => toolbar::shields(browser, palette, cx),
            Popup::Proxy => toolbar::proxy(browser, palette, cx),
            Popup::Extensions => toolbar::extensions(browser, palette, cx),
            Popup::Downloads => toolbar::downloads(browser, palette, cx),
            Popup::Profile => toolbar::profile(browser, palette, cx),
            Popup::Workspaces => menus::workspaces(browser, palette, cx),
            Popup::Bookmarks => bookmarks::manager(browser, palette, cx),
            Popup::History => bookmarks::history(browser, palette, cx),
            Popup::Folder(index) => bookmarks::folder(browser, index, palette, cx),
            Popup::MoveBookmark(index, child) => {
                bookmarks::destinations(browser, index, child, palette, cx)
            }
            Popup::RenameBookmark(..) => input(browser, "Rename Bookmark", "Save", palette, cx),
            // Drawn as a dialog of its own (`folder_dialog`); this is what a panel would show.
            Popup::AddFolder(_) => {
                input(browser, "New Bookmark Folder", "Create Folder", palette, cx)
            }
            Popup::AddWorkspace => input(browser, "New Workspace", "Create Workspace", palette, cx),
            Popup::RenameWorkspace(_) => {
                input(browser, "Rename Workspace", "Rename Workspace", palette, cx)
            }
            Popup::GroupTab(_) => input(browser, "Tab Group", "Group Tab", palette, cx),
            Popup::RenameGroup(_) => input(browser, "Tab Group", "Rename Group", palette, cx),
            Popup::AddFavorite => input(browser, "Pin a Favorite", "Pin Address", palette, cx),
            Popup::AddShortcut => input(browser, "Add a Shortcut", "Add Address", palette, cx),
        });
    div()
        .id("browser-popup")
        .relative()
        .occlude()
        .rounded(px(if popup.toolbar_menu() {
            toolbar::CORNER_RADIUS as f32
        } else if popup.at_pointer() {
            12.
        } else {
            20.
        }))
        .border_1()
        .border_color(rgb(palette.outline))
        .bg(rgb(if matches!(popup, Popup::Shields | Popup::Proxy) {
            // The raised plane Lively puts its popovers on.
            crate::controls::Tones::of(palette).raised
        } else if popup.toolbar_menu() {
            toolbar::surface(palette)
        } else {
            palette.surface
        }))
        .shadow(palette.panel_lift())
        .child(content)
        .when(!popup.at_pointer() && !popup.toolbar_menu(), |panel| {
            panel.child(
                div().absolute().top(px(8.)).right(px(8.)).child(
                    round_button("close-popup", 26., palette, true)
                        .child(icon("close", 12., palette.muted))
                        .on_click(cx.listener(|view, _, window, cx| view.close_popup(window, cx))),
                ),
            )
        })
        .on_mouse_down_out(
            cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                // A press on the button that opened a panel is that button's click, which closes it.
                let outside = popup.at_pointer()
                    || (popup.closes_on_outside_press()
                        && !view.popup_openers.on(popup, event.position));
                if outside && event.button == gpui::MouseButton::Left && view.popup == Some(popup) {
                    view.close_popup(window, cx);
                }
            }),
        )
        .with_animation(
            "browser-popup-enter",
            Animation::new(Duration::from_millis(140)).with_easing(|t| 1. - (1. - t).powi(3)),
            |panel, t| panel.opacity(t),
        )
}

pub(super) fn menu_body(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(5.))
        .text_color(rgb(palette.ink))
}

pub(super) fn separator(palette: Palette) -> Div {
    div()
        .h(px(1.))
        .mx(px(8.))
        .my(px(4.))
        .bg(rgb(palette.outline))
}

pub(super) fn body(title: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(6.))
        .text_color(rgb(palette.ink))
        .child(
            div()
                .h(px(30.))
                .flex()
                .items_center()
                .pl(px(10.))
                .pr(px(28.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().min_w_0().truncate().child(title.into())),
        )
}

pub(super) fn detail(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .px(px(10.))
        .py(px(5.))
        .text_size(px(12.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

pub(super) fn scroll(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .max_h(px(198.))
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
}

pub(super) fn row(
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    icon_row(id, icon(glyph, 14., palette.muted), label, palette)
}

pub(super) fn icon_row(
    id: impl Into<ElementId>,
    icon: impl IntoElement,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(9.))
        .rounded(px(10.))
        .text_size(px(12.5))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(icon)
        .child(div().min_w_0().truncate().child(label.into()))
}

fn input(
    browser: &BrowserWindow,
    title: &'static str,
    action: &'static str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body(title, palette)
        .child(
            div()
                .flex()
                .items_center()
                .px(px(8.))
                .m(px(4.))
                .border_1()
                .border_color(rgb(palette.outline))
                .rounded(px(9.))
                .text_size(px(13.))
                .line_height(px(16.))
                .bg(rgb(palette.plate))
                .child(browser.popup_input.clone()),
        )
        .child(
            row("submit-popup", "check", action, palette)
                .on_click(cx.listener(|view, _, window, cx| view.submit_popup(window, cx))),
        )
}
