pub(crate) mod command_bar;
mod context;
pub(crate) mod folder_dialog;
mod form;
mod lasso;
pub(crate) mod look;
mod menus;
pub(crate) mod native;
mod openers;
mod site;
mod task_manager;
pub(crate) mod toolbar;

pub(crate) use look::corner;
pub(super) use look::{body, detail, icon_row, menu_body, row, scroll, separator};
pub(crate) use openers::Openers;
pub(crate) use site::SitePage;

use std::time::Duration;

use browser_core::TabId;
use design_tokens::{Tokens, motion, popup as measure};
use gpui::{Animation, AnimationExt as _, Context, div, prelude::*, px};

use crate::{lively::Palette, window::BrowserWindow};

use self::form::Form;
use super::bookmarks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Popup {
    More,
    ReadingList,
    /// The tabs with media, to play, pause or go to.
    Media,
    Page,
    Share,
    Address,
    StartPage,
    TabBar,
    BookmarkBar,
    TabSearch,
    /// The command bar, which the address opens: its field, and what it can go to.
    CommandBar,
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
    /// The choice of an icon for the workspace at this place in the list.
    WorkspaceIcon(usize),
    GroupTab(TabId),
    /// Renames the group the tab is in.
    RenameGroup(TabId),
    /// The menu of the group the tab is in, from the group's label in the strip of tabs.
    GroupMenu(TabId),
    AddShortcut,
    /// The pages back or forward of the tab's page, from a long press or right click on Back
    /// or Forward.
    NavigationHistory(TabId),
    /// The menu behind ⋯ in the agent panel's header.
    SidMore,
    /// The menus that hang from the agent panel's composer.
    SidOptions,
    SidAutonomy,
    SidModel,
}

impl Popup {
    pub(crate) fn composer(self) -> bool {
        matches!(self, Self::SidOptions | Self::SidAutonomy | Self::SidModel)
    }

    /// The menu the agent's panel draws in itself, where it covers no page.
    pub(crate) fn in_agent_panel(self) -> bool {
        matches!(self, Self::SidMore)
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
        )
    }

    /// Windows: drawn in a panel of its own, past the browser window's edges, so that those do not
    /// cut it off (`toolbar/panel/windows.rs`). The toolbar's menus and the menus opened at the
    /// pointer are.
    #[cfg(target_os = "windows")]
    pub(crate) fn in_own_window(self) -> bool {
        self.toolbar_menu() || (self.at_pointer() && !matches!(self, Self::LassoActions))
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
                | Self::WorkspaceIcon(_)
                | Self::GroupTab(_)
                | Self::RenameGroup(_)
        )
    }

    /// The panels of the sidebar that close when the window is pressed anywhere outside them,
    /// which the others, with a button of their own to close them, do not yet.
    pub(crate) fn closes_on_outside_press(self) -> bool {
        matches!(
            self,
            Self::Workspaces
                | Self::AddWorkspace
                | Self::WorkspaceIcon(_)
                | Self::TabSearch
                | Self::CommandBar
        )
    }

    /// The panels that carry their own way of being closed in their head, or none at all, as the
    /// canvas's popovers do: a press outside them closes them.
    pub(crate) fn has_own_head(self) -> bool {
        matches!(self, Self::TabSearch | Self::Extensions | Self::CommandBar)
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
        .unwrap_or_else(|| {
            // The form that asks one line, `label` over the field.
            let ask =
                |form: Form, label| form::input(browser, form, label, context_window, palette, cx);
            match popup {
                Popup::More => toolbar::browser_menu(browser, palette, cx),
                Popup::ReadingList => toolbar::reading_list(browser, palette, cx),
                Popup::Media => toolbar::media(browser, palette, cx),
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
                | Popup::SidMore
                | Popup::SidOptions
                | Popup::SidAutonomy
                | Popup::SidModel
                // Drawn as a dialog of its own (`palette`).
                | Popup::CommandBar => div(),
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
                Popup::LassoActions => lasso::panel(browser, palette, cx),
                Popup::NewBookmark(_) => {
                    form::bookmark(browser, "New Bookmark", context_window, palette, cx)
                }
                Popup::EditBookmark(..) => {
                    form::bookmark(browser, "Edit Bookmark", context_window, palette, cx)
                }
                Popup::BookmarkTabs => ask(Form::new("Bookmark All Tabs", "Create"), "Folder name"),
                Popup::NameWindow => form::window_name(browser, context_window, palette, cx),
                Popup::TaskManager => task_manager::panel(palette, cx),
                Popup::AddBookmark => ask(Form::new("New Bookmark", "Add"), "Address"),
                Popup::Site => site::panel(browser, palette, cx),
                Popup::Shields => toolbar::shields(browser, palette, cx),
                Popup::Proxy => toolbar::proxy(browser, palette, cx),
                Popup::Extensions => toolbar::extensions(browser, palette, cx),
                Popup::Downloads => toolbar::downloads(browser, palette, cx),
                Popup::Profile => toolbar::profile(browser, palette, cx),
                Popup::Workspaces => menus::workspaces(browser, palette, cx),
                Popup::WorkspaceIcon(index) => menus::workspace_icons(browser, index, palette, cx),
                Popup::Bookmarks => bookmarks::manager(browser, palette, cx),
                Popup::History => bookmarks::history(browser, palette, cx),
                Popup::Folder(index) => bookmarks::folder(browser, index, palette, cx),
                Popup::MoveBookmark(index, child) => {
                    bookmarks::destinations(browser, index, child, palette, cx)
                }
                Popup::RenameBookmark(..) => ask(Form::new("Rename Bookmark", "Save"), "Name"),
                // Drawn as a dialog of its own (`folder_dialog`); this is what a panel would show.
                Popup::AddFolder(_) => {
                    ask(Form::new("New Bookmark Folder", "Create"), "Folder name")
                }
                Popup::AddWorkspace => ask(Form::new("New Workspace", "Create"), "Name"),
                Popup::GroupTab(_) => ask(Form::new("Tab Group", "Create"), "Name"),
                Popup::RenameGroup(_) => ask(Form::new("Tab Group", "Save"), "Name"),
                Popup::AddFavorite => ask(Form::new("Pin a Favorite", "Pin"), "Address"),
                Popup::AddShortcut => ask(Form::new("Add a Shortcut", "Add"), "Address"),
            }
        });
    let tokens = Tokens::of(palette.dark);
    let enter = if crate::chrome::motion::reduced() {
        1
    } else {
        measure::ENTER_MS
    };
    #[cfg(target_os = "windows")]
    let in_panel = toolbar::drawing_in_panel();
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
                // Windows: a panel of its own closes the menu itself; positions there are not the
                // browser window's.
                #[cfg(target_os = "windows")]
                if in_panel {
                    return;
                }
                // A press on the button that opened a panel is that button's click, which closes it.
                // A menu that hangs from a button of the toolbar (a split view's) marks it, and the
                // menus opened where the pointer was have no button to mark.
                let outside = (popup.at_pointer() || popup.closes_on_outside_press())
                    && !view.popup_openers.on(popup, event.position);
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
