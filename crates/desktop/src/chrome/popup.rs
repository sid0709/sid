mod bookmark_editor;
mod context;
pub(crate) mod folder_dialog;
mod lasso;
pub(crate) mod look;
mod menus;
mod openers;
mod site;
mod task_manager;
use bookmark_editor::bookmark_editor;
pub(crate) mod native;
pub(crate) mod toolbar;

pub(crate) use look::corner;
use look::field;
pub(super) use look::{body, detail, icon_row, menu_body, row, scroll, separator};
pub(crate) use openers::Openers;
pub(crate) use site::SitePage;

use std::time::Duration;

use browser_core::TabId;
use design_tokens::{Tokens, motion, popup as measure};
use gpui::{Animation, AnimationExt as _, Context, Div, div, prelude::*, px};

use crate::{lively::Palette, window::BrowserWindow};

use super::bookmarks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    /// The context menus of the tabs and of the strip they stand in, which the window draws
    /// itself on every system, 240 wide as the canvas draws them, rather than asking the system
    /// for a menu.
    pub(crate) fn drawn_by_window(self) -> bool {
        matches!(self, Self::Tab(_) | Self::GroupMenu(_) | Self::TabBar)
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
        )
    }

    /// The panels of the sidebar that close when the window is pressed anywhere outside them,
    /// which the others, with a button of their own to close them, do not yet.
    pub(crate) fn closes_on_outside_press(self) -> bool {
        matches!(
            self,
            Self::Workspaces | Self::AddWorkspace | Self::RenameWorkspace(_) | Self::TabSearch
        )
    }

    /// The panels that carry their own way of being closed in their head, or none at all, as the
    /// canvas's popovers do: a press outside them closes them.
    pub(crate) fn has_own_head(self) -> bool {
        matches!(self, Self::TabSearch | Self::Extensions)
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
            Popup::TabSearch => {
                // As tall as the window leaves it under the button, and at most the canvas's 620.
                let height = context_window.map_or(measure::TABS_MAX_HEIGHT, |window| {
                    window.viewport_size().height.to_f64() as f32
                });
                let top = browser
                    .popup_anchor
                    .map_or(44., |point| point.y.to_f64() as f32);
                let room = (height - top - 8.).clamp(240., measure::TABS_MAX_HEIGHT);
                context::tab_search(browser, room, palette, cx)
            }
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
    let tokens = Tokens::of(palette.dark);
    let enter = if crate::chrome::motion::reduced() {
        1
    } else {
        measure::ENTER_MS
    };
    div()
        .id("browser-popup")
        .relative()
        .occlude()
        .rounded(px(look::corner(popup)))
        .bg(tokens.card)
        // The card has no border, as the canvas's, and no shadow: whoever puts it on the window
        // gives it the lift (`look::lifted`), which a box that scrolls it would cut off.
        .child(content)
        .when(
            !popup.at_pointer() && !popup.toolbar_menu() && !popup.has_own_head(),
            |panel| {
                panel.child(
                    div().absolute().top(px(8.)).right(px(8.)).child(
                        look::close_button(palette).on_click(
                            cx.listener(|view, _, window, cx| view.close_popup(window, cx)),
                        ),
                    ),
                )
            },
        )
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
            Animation::new(Duration::from_millis(enter)).with_easing(motion::ease),
            |panel, t| panel.opacity(t),
        )
}

fn input(
    browser: &BrowserWindow,
    title: &'static str,
    action: &'static str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body(title, palette)
        .child(field(palette).child(browser.popup_input.clone()))
        .child(
            row("submit-popup", "check", action, palette)
                .on_click(cx.listener(|view, _, window, cx| view.submit_popup(window, cx))),
        )
}
