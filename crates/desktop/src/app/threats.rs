//! The lists of dangerous sites, one set for the whole app, kept in `SafeBrowsing` beside the
//! profiles. They are read off the main thread at launch and checked again when a day has
//! passed; until they are in place nothing is warned about.

use std::time::Duration;

use gpui::{App, AppContext as _, Timer};

use super::Profiles;

/// How often the lists are checked for being a day old while the app runs.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3_600);

pub(super) fn start(cx: &mut App) {
    let folder = cx.global::<Profiles>().root.join("SafeBrowsing");
    cx.spawn(async move |cx| {
        let loading = folder.clone();
        cx.background_spawn(async move { engine_cef::threats::load(&loading) })
            .await;
        loop {
            let updating = folder.clone();
            cx.background_spawn(async move { engine_cef::threats::update_if_due(&updating) })
                .await;
            Timer::after(CHECK_EVERY).await;
            if cx.update(|_| ()).is_err() {
                break;
            }
        }
    })
    .detach();
}
