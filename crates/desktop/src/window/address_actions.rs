//! Browser commands the address bar finds by name, such as "new window" or "zoom in".

use browser_core::NavigationCommand;
use gpui::{ClipboardItem, Context, Window};

use super::BrowserWindow;

pub(super) type Run = fn(&mut BrowserWindow, &mut Window, &mut Context<BrowserWindow>);

pub(super) struct Command {
    pub(super) label: &'static str,
    /// Other words that find the command, besides the words of its label.
    keywords: &'static str,
    /// Whether the command also works in a private window.
    private: bool,
    pub(super) run: Run,
}

pub(super) const COMMANDS: &[Command] = &[
    Command {
        label: "New Tab",
        keywords: "open",
        private: true,
        run: |view, window, cx| view.new_tab(window, cx),
    },
    Command {
        label: "New Window",
        keywords: "open",
        private: false,
        run: |view, window, cx| view.open_new_window(view.kind.regular(), window, cx),
    },
    Command {
        label: "New Incognito Window",
        keywords: "private",
        private: true,
        run: |view, window, cx| view.open_new_window(view.kind.incognito(), window, cx),
    },
    Command {
        label: "Close Tab",
        keywords: "quit",
        private: true,
        run: |view, window, cx| {
            if let Some(id) = view.tabs.active().map(|tab| tab.id) {
                view.close(id, window, cx);
            }
        },
    },
    Command {
        label: "Reopen Closed Tab",
        keywords: "undo restore",
        private: false,
        run: |view, window, cx| view.reopen_tab(window, cx),
    },
    Command {
        label: "Reload",
        keywords: "refresh",
        private: true,
        run: |view, _, _| view.reload(false),
    },
    Command {
        label: "Back",
        keywords: "previous",
        private: true,
        run: |view, _, _| view.command(NavigationCommand::Back),
    },
    Command {
        label: "Forward",
        keywords: "next",
        private: true,
        run: |view, _, _| view.command(NavigationCommand::Forward),
    },
    Command {
        label: "Find in Page",
        keywords: "search text",
        private: true,
        run: |view, window, cx| view.show_find(window, cx),
    },
    Command {
        label: "Zoom In",
        keywords: "bigger larger",
        private: true,
        run: |view, _, cx| view.change_zoom(Some(true), cx),
    },
    Command {
        label: "Zoom Out",
        keywords: "smaller",
        private: true,
        run: |view, _, cx| view.change_zoom(Some(false), cx),
    },
    Command {
        label: "Actual Size",
        keywords: "reset zoom default",
        private: true,
        run: |view, _, cx| view.change_zoom(None, cx),
    },
    Command {
        label: "Bookmark This Page",
        keywords: "star save",
        private: false,
        run: |view, _, cx| view.toggle_bookmark(cx),
    },
    Command {
        label: "Copy Link",
        keywords: "address url",
        private: true,
        run: |view, _, cx| view.copy_address(cx),
    },
    Command {
        label: "Copy Clean Link",
        keywords: "tracking address url",
        private: true,
        run: |view, _, cx| view.copy_clean_address(cx),
    },
    Command {
        label: "Print",
        keywords: "page",
        private: true,
        run: |view, _, _| view.command(NavigationCommand::Print),
    },
    Command {
        label: "Reading Mode",
        keywords: "reader simplify",
        private: true,
        run: |view, window, cx| {
            if let Some(id) = view.tabs.active().map(|tab| tab.id) {
                view.reading_mode(id, window, cx);
            }
        },
    },
    Command {
        label: "Start Page",
        keywords: "home new tab",
        private: true,
        run: |view, window, cx| view.open_home(window, cx),
    },
    Command {
        label: "History",
        keywords: "visited",
        private: false,
        run: |view, window, cx| view.open_builtin("sid://settings/history", window, cx),
    },
    Command {
        label: "Bookmarks",
        keywords: "favorites saved",
        private: false,
        run: |view, window, cx| view.open_builtin("sid://settings/bookmarks", window, cx),
    },
    Command {
        label: "Open Site as App",
        keywords: "install web app pwa standalone window shortcut",
        private: false,
        run: |view, _, cx| view.open_site_as_app(cx),
    },
    Command {
        label: "Collections",
        keywords: "clips boards saved notes text pictures",
        private: false,
        run: |view, window, cx| view.open_builtin("sid://settings/collections", window, cx),
    },
    Command {
        label: "Downloads",
        keywords: "files",
        private: true,
        run: |view, window, cx| view.open_builtin("sid://settings/downloads/history", window, cx),
    },
    Command {
        label: "Extensions",
        keywords: "add-ons plugins",
        private: true,
        run: |view, window, cx| view.open_builtin("sid://settings/extensions", window, cx),
    },
    Command {
        label: "Settings",
        keywords: "preferences options",
        private: true,
        run: |view, window, cx| view.open_builtin("sid://settings", window, cx),
    },
    Command {
        label: "Ask the Agent",
        keywords: "sid ai assistant",
        private: false,
        run: |view, window, cx| view.toggle_agent(window, cx),
    },
    Command {
        label: "Show Full URLs",
        keywords: "address toggle",
        private: true,
        run: |view, window, cx| view.toggle_full_urls(window, cx),
    },
];

/// The commands whose label or keywords hold every word of `text`, in list order.
pub(super) fn matching(text: &str, private: bool) -> Vec<usize> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    COMMANDS
        .iter()
        .enumerate()
        .filter(|(_, command)| {
            (!private || command.private)
                && words.iter().all(|word| {
                    command.label.to_lowercase().contains(word)
                        || command.keywords.contains(word.as_str())
                })
        })
        .map(|(index, _)| index)
        .collect()
}

impl BrowserWindow {
    /// Copies the active page's address with tracking parameters taken out.
    pub(crate) fn copy_clean_address(&self, cx: &mut Context<Self>) {
        if let Some(tab) = self
            .tabs
            .active()
            .filter(|tab| tab.address != browser_core::NEW_TAB)
        {
            let address = browser_core::clean_link(&tab.address);
            cx.write_to_clipboard(ClipboardItem::new_string(address));
        }
    }
}
