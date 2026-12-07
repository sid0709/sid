//! The jump list of Sid's taskbar button on Windows: New Window, New Private Window, and the pages
//! most recently closed, the counterpart of the Dock menu on the Mac.
//!
//! Every entry starts `SID.exe` with arguments (`--new-window`, `--new-private-window`, or a web
//! address); the Sid that is already running takes the launch (`app/instance.rs`), so choosing one
//! opens a window in the last-used profile. The list follows that profile's recently closed
//! tabs, which a private or guest window never adds to, and leaves out tabs kept in a container.
//!
//! The shell keeps the list after Sid quits, so it is set from what the profile holds now, and
//! only when that changed: the check runs about twice a second and costs a clone of a short list.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use browser_core::{ClosedRecord, ClosedTab};
use gpui::{App, Global};
use platform_windows::jump_list::{self, JumpList, MAX_RECENT, Recent, Task};

use super::{
    Profiles, RuntimeSettings,
    command_line::{NEW_PRIVATE_WINDOW, NEW_WINDOW},
};
use crate::locale::t;

/// How many engine polls (10 ms each) lie between two looks at the profile.
const LOOK_EVERY: u32 = 50;

/// The list for a profile whose recently closed pages are `closed` (oldest first, as the profile
/// keeps them). A private window is offered only where the policy allows one.
fn build(private_windows: bool, closed: &[ClosedRecord]) -> JumpList {
    let mut tasks = vec![Task {
        title: t("New Window").to_owned(),
        arguments: jump_list::command_line(&[NEW_WINDOW]),
        description: t("Open a new Sid window").to_owned(),
    }];
    if private_windows {
        tasks.push(Task {
            title: t("New Private Window").to_owned(),
            arguments: jump_list::command_line(&[NEW_PRIVATE_WINDOW]),
            description: t("Open a new private Sid window").to_owned(),
        });
    }
    JumpList {
        tasks,
        recent_title: t("Recently closed").to_owned(),
        recent: recent_pages(closed),
    }
}

/// The pages to offer again, newest first. A group counts as its tabs. A tab kept in a container
/// stays out, as the container is meant to keep that identity apart.
fn recent_pages(closed: &[ClosedRecord]) -> Vec<Recent> {
    let page = |tab: &ClosedTab| {
        tab.container.is_none().then(|| Recent {
            title: tab.title.clone(),
            url: tab.address.clone(),
        })
    };
    closed
        .iter()
        .rev()
        .flat_map(|record| match record {
            ClosedRecord::Tab(tab) => vec![page(tab)],
            ClosedRecord::Group { tabs, .. } => tabs.iter().rev().map(page).collect(),
        })
        .flatten()
        .take(MAX_RECENT)
        .collect()
}

struct State {
    ticks: u32,
    /// What the shell was last given.
    set: Option<JumpList>,
    /// Whether a failure was already written to the log.
    reported: bool,
}

impl Global for State {}

/// Looks at the last-used profile now and then, and gives the shell the list when it changed.
/// Called from the engine loop.
pub(super) fn poll(cx: &mut App) {
    if cx.try_global::<State>().is_none() {
        cx.set_global(State {
            ticks: 0,
            set: None,
            reported: false,
        });
    }
    let state = cx.global_mut::<State>();
    state.ticks += 1;
    if state.ticks < LOOK_EVERY {
        return;
    }
    state.ticks = 0;
    // Nothing is set before a profile is open: the shell still holds the last run's list.
    let profiles = cx.global::<Profiles>();
    let Some(store) = profiles
        .stores
        .get(&profiles.directory.last_used)
        .and_then(std::rc::Weak::upgrade)
    else {
        return;
    };
    let private = cx
        .global::<RuntimeSettings>()
        .policy()
        .policy
        .allows_incognito();
    let list = jump_list::normalize(&build(private, &store.closed_records()), MAX_RECENT);
    if cx.global::<State>().set.as_ref() == Some(&list) {
        return;
    }
    let result = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|exe| jump_list::set(&exe, &list).map_err(|error| error.to_string()));
    let state = cx.global_mut::<State>();
    match result {
        // Windows may cut the list shorter than asked (the person's settings), so what was
        // given, not what Windows kept, is what is compared next time.
        Ok(()) => state.set = Some(list),
        Err(error) if !state.reported => {
            state.reported = true;
            eprintln!("Sid: could not update the jump list: {error}");
        }
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use browser_core::GroupColor;

    use super::*;

    fn tab(title: &str, address: &str) -> ClosedTab {
        ClosedTab {
            address: address.to_owned(),
            title: title.to_owned(),
            pinned: false,
            workspace: 0,
            group: None,
            group_color: GroupColor::default(),
            container: None,
        }
    }

    #[test]
    fn the_tasks_start_a_window_and_a_private_window() {
        let list = build(true, &[]);
        let arguments: Vec<_> = list
            .tasks
            .iter()
            .map(|task| task.arguments.as_str())
            .collect();
        assert_eq!(arguments, ["--new-window", "--new-private-window"]);
        assert_eq!(list.recent_title, "Recently closed");
        let without = build(false, &[]);
        assert_eq!(without.tasks.len(), 1);
        assert_eq!(without.tasks[0].arguments, "--new-window");
    }

    #[test]
    fn the_newest_closed_page_comes_first_and_a_group_counts_as_its_tabs() {
        let closed = [
            ClosedRecord::Tab(tab("Old", "https://old.example/")),
            ClosedRecord::Group {
                title: "Work".to_owned(),
                color: GroupColor::default(),
                tabs: vec![
                    tab("A", "https://a.example/"),
                    tab("B", "https://b.example/"),
                ],
            },
            ClosedRecord::Tab(tab("New", "https://new.example/")),
        ];
        let urls: Vec<_> = recent_pages(&closed)
            .into_iter()
            .map(|page| page.url)
            .collect();
        assert_eq!(
            urls,
            [
                "https://new.example/",
                "https://b.example/",
                "https://a.example/",
                "https://old.example/"
            ]
        );
    }

    #[test]
    fn a_tab_in_a_container_is_left_out() {
        let mut private = tab("Bank", "https://bank.example/");
        private.container = Some("Banking".to_owned());
        let closed = [
            ClosedRecord::Tab(private),
            ClosedRecord::Tab(tab("News", "https://news.example/")),
        ];
        let pages = recent_pages(&closed);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].url, "https://news.example/");
    }

    #[test]
    fn no_more_than_the_limit_is_offered() {
        let closed: Vec<_> = (0..30)
            .map(|number| ClosedRecord::Tab(tab("Page", &format!("https://example.com/{number}"))))
            .collect();
        let pages = recent_pages(&closed);
        assert_eq!(pages.len(), MAX_RECENT);
        assert_eq!(pages[0].url, "https://example.com/29");
    }

    #[test]
    fn the_shell_only_gets_pages_it_can_launch() {
        let closed = [
            ClosedRecord::Tab(tab("Mine", "sid://settings")),
            ClosedRecord::Tab(tab("Script", "javascript:alert(1)")),
            ClosedRecord::Tab(tab("Fine", "https://fine.example/")),
        ];
        let list = jump_list::normalize(&build(true, &closed), MAX_RECENT);
        let urls: Vec<_> = list.recent.iter().map(|page| page.url.as_str()).collect();
        assert_eq!(urls, ["https://fine.example/"]);
    }
}
