use std::time::Duration;

use gpui::{AppContext as _, Context, PromptLevel, Window};

use crate::{
    app::{proxy::AppRoute, request_quit},
    update::{self, Available},
    window::BrowserWindow,
};

/// How long the release server may take to answer a request that is not for a whole archive.
const ANSWER_TIME: Duration = Duration::from_secs(12);
/// What a person is told to do when the profile's proxy is not up, after the sentence that says
/// nothing was sent.
const WAY_OUT: &str = "Open the releases page and download the release there.";

/// The agent a request for an update goes out by: the way this window's pages go out, through
/// its profile's proxy when it has one, and not at all while that proxy is not connected. `Err`
/// is the sentence for the status line then, which says what to do instead.
fn agent_for(route: AppRoute, limit: Duration) -> Result<ureq::Agent, String> {
    match route.refusal() {
        Some(refusal) => Err(format!("{refusal} {WAY_OUT}")),
        None => route.agent(limit),
    }
}

/// What the status line of Settings says when a check that asks nothing comes back, and whether
/// it is a failure.
fn fetched_status(result: &Result<update::Refreshed, String>) -> (String, bool) {
    use crate::locale::phrase;
    match result {
        Ok(found) => match (&found.ready, &found.newest, &found.failed) {
            (Some(ready), _, _) => (
                phrase(
                    "Sid {} is downloaded and checked. Sid puts it in place when you quit.",
                    &[ready],
                ),
                false,
            ),
            (None, Some(newest), Some(reason)) => (
                phrase(
                    "Sid {} is available, but it could not be downloaded: {}",
                    &[newest, reason],
                ),
                true,
            ),
            (None, Some(newest), None) => (
                phrase(
                    "Sid {} is available. This copy cannot update itself; download it from the releases page.",
                    &[newest],
                ),
                false,
            ),
            (None, None, _) => ("No newer published Sid release was found.".into(), false),
        },
        Err(error) => (error.clone(), true),
    }
}

impl BrowserWindow {
    pub(super) fn check_release(&self, window: &mut Window, cx: &mut Context<Self>) {
        // A profile that keeps updates automatic is never asked: Check fetches a newer release as
        // the background look does, and Sid puts it in place when it quits.
        if !self.kind.is_private() && self.profile.preferences.auto_updates() {
            self.fetch_release(cx);
            return;
        }
        let agent = match agent_for(self.network_route(cx), ANSWER_TIME) {
            Ok(agent) => agent,
            Err(refusal) => {
                self.internal_pages.status(refusal, true);
                self.refresh_settings_page();
                return;
            }
        };
        let check = cx.background_spawn(async move { update::check_with(&agent) });
        cx.spawn_in(window, async move |view, cx| {
            let result = check.await;
            let prompt = view
                .update_in(cx, |browser, window, cx| match result {
                    Ok(Some(update)) => {
                        crate::app::updates::answered(Some(&update.version), cx);
                        browser
                            .internal_pages
                            .set_update(crate::app::updates::notice(cx));
                        browser.refresh_settings_page();
                        let message =
                            crate::locale::phrase("Sid {} is available.", &[&update.version]);
                        let buttons: &[&str] = if update.can_install() {
                            &[
                                crate::locale::t("Close"),
                                crate::locale::t("Install update"),
                                crate::locale::t("Open releases"),
                            ]
                        } else {
                            &[crate::locale::t("Close"), crate::locale::t("Open releases")]
                        };
                        let answer = window.prompt(PromptLevel::Info, &message, None, buttons, cx);
                        Some((update, answer))
                    }
                    Ok(None) => {
                        crate::app::updates::answered(None, cx);
                        browser
                            .internal_pages
                            .set_update(crate::app::updates::notice(cx));
                        browser
                            .internal_pages
                            .status("No newer published Sid release was found.", false);
                        browser.refresh_settings_page();
                        None
                    }
                    Err(error) => {
                        browser.internal_pages.status(error, true);
                        browser.refresh_settings_page();
                        None
                    }
                })
                .ok()
                .flatten();
            let Some((update, answer)) = prompt else {
                return;
            };
            let can_install = update.can_install();
            let answer = answer.await;
            if can_install && answer == Ok(1) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.install_release(update, window, cx)
                });
            } else if answer == Ok(if can_install { 2 } else { 1 }) {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.open_url(update::RELEASES_PAGE.into(), true, window, cx)
                });
            }
        })
        .detach();
    }

    /// Check, for a profile that keeps updates automatic: without a dialog, a newer release is
    /// downloaded and checked and waits for Sid to quit, and the status line says how it went.
    fn fetch_release(&self, cx: &mut Context<Self>) {
        let agent = match agent_for(self.network_route(cx), ANSWER_TIME) {
            Ok(agent) => agent,
            Err(refusal) => {
                self.internal_pages.status(refusal, true);
                self.refresh_settings_page();
                return;
            }
        };
        let view = cx.weak_entity();
        let started = crate::app::updates::look_now(
            agent,
            move |result, cx| {
                let _ = view.update(cx, |browser, cx| {
                    browser
                        .internal_pages
                        .set_update(crate::app::updates::notice(cx));
                    let (message, error) = fetched_status(result);
                    browser.internal_pages.status(message, error);
                    browser.refresh_settings_page();
                });
            },
            cx,
        );
        if started {
            self.internal_pages
                .status("Looking for a newer Sid release…", false);
        } else {
            self.internal_pages.status(
                "Sid is already looking for a newer release. Settings shows what it finds.",
                false,
            );
        }
        self.refresh_settings_page();
    }

    /// Asks, then restarts into the copy the last update kept beside this one. That copy takes
    /// this one's place and this one is deleted; settings and data stay where they are.
    pub(super) fn go_back_release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(previous) = update::previous_copy() else {
            self.internal_pages
                .status("There is no earlier copy of Sid to go back to.", true);
            self.refresh_settings_page();
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &crate::locale::phrase("Go back to Sid {}?", &[&previous.version()]),
            Some(
                crate::locale::t("Sid restarts into the earlier copy and this version is deleted. Your settings, bookmarks and history stay, though anything a newer version added may be ignored."),
            ),
            &[crate::locale::t("Cancel"), crate::locale::t("Go back")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if answer.await != Ok(1) {
                return;
            }
            // Checking the kept copy (macOS verifies its code signature) takes a moment.
            let result = cx
                .background_spawn(async move { update::roll_back_on_exit(&previous) })
                .await;
            let _ = view.update_in(cx, |browser, _, cx| match result {
                Ok(()) => request_quit(cx),
                Err(error) => {
                    browser.internal_pages.status(error, true);
                    browser.refresh_settings_page();
                }
            });
        })
        .detach();
    }

    /// Downloads and verifies the release, then offers to restart into it.
    fn install_release(&self, update: Available, window: &mut Window, cx: &mut Context<Self>) {
        let version = update.version.to_string();
        // The way out is asked for again: the window's profile may have got a proxy, or lost its
        // connection, since the check.
        let agent = match agent_for(self.network_route(cx), ANSWER_TIME) {
            Ok(agent) => agent,
            Err(refusal) => {
                self.internal_pages.status(refusal, true);
                self.refresh_settings_page();
                return;
            }
        };
        self.internal_pages
            .status(format!("Downloading Sid {version}…"), false);
        self.refresh_settings_page();
        let download = cx.background_spawn(async move { update::download(&update, &agent) });
        cx.spawn_in(window, async move |view, cx| {
            let result = download.await;
            let prompt = view
                .update_in(cx, |browser, window, cx| match result {
                    Ok(staged) => {
                        let message =
                            crate::locale::phrase("Sid {} is ready to install.", &[&version]);
                        browser.internal_pages.status(message.clone(), false);
                        browser.refresh_settings_page();
                        let answer = window.prompt(
                            PromptLevel::Info,
                            &message,
                            None,
                            &[crate::locale::t("Later"), crate::locale::t("Restart Sid")],
                            cx,
                        );
                        Some((staged, answer))
                    }
                    Err(error) => {
                        browser.internal_pages.status(error, true);
                        browser.refresh_settings_page();
                        None
                    }
                })
                .ok()
                .flatten();
            let Some((staged, answer)) = prompt else {
                return;
            };
            if answer.await == Ok(1) {
                let _ = view.update_in(cx, |browser, _, cx| {
                    match update::install_on_exit(&staged) {
                        Ok(()) => request_quit(cx),
                        Err(error) => {
                            browser.internal_pages.status(error, true);
                            browser.refresh_settings_page();
                        }
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_route_has_no_agent_and_says_what_to_do_instead() {
        let refusal = agent_for(AppRoute::Closed, ANSWER_TIME).expect_err("nothing may be sent");
        assert_eq!(
            refusal,
            "The profile’s proxy is not connected, so nothing was sent from this computer. \
             Open the releases page and download the release there."
        );
        // The status line tells it in Korean as one sentence.
        let (korean, _) =
            crate::locale::testing::drawn_in(true, || crate::locale::message(refusal.clone()));
        assert_ne!(korean, refusal);
        assert!(korean.contains("릴리스 페이지"), "{korean}");
    }

    fn found(
        newest: Option<&str>,
        ready: Option<&str>,
        failed: Option<&str>,
    ) -> Result<update::Refreshed, String> {
        let version = |text: &str| semver::Version::parse(text).unwrap();
        Ok(update::Refreshed {
            newest: newest.map(version),
            ready: ready.map(version),
            failed: failed.map(str::to_owned),
        })
    }

    /// What the status line says in English.
    fn english(result: Result<update::Refreshed, String>) -> (String, bool) {
        crate::locale::testing::drawn_in(false, || fetched_status(&result)).0
    }

    #[test]
    fn a_check_that_asks_nothing_tells_its_answer_on_the_status_line() {
        assert_eq!(
            english(found(Some("2.1.0"), Some("2.1.0"), None)),
            (
                "Sid 2.1.0 is downloaded and checked. Sid puts it in place when you quit.".into(),
                false
            )
        );
        assert_eq!(
            english(found(Some("2.1.0"), None, Some("No space left."))),
            (
                "Sid 2.1.0 is available, but it could not be downloaded: No space left.".into(),
                true
            )
        );
        assert_eq!(
            english(found(Some("2.1.0"), None, None)),
            (
                "Sid 2.1.0 is available. This copy cannot update itself; download it from the \
                 releases page."
                    .into(),
                false
            )
        );
        assert_eq!(
            english(found(None, None, None)),
            ("No newer published Sid release was found.".into(), false)
        );
        assert_eq!(
            english(Err("The release server did not answer.".into())),
            ("The release server did not answer.".into(), true)
        );
    }

    #[test]
    fn the_status_line_tells_a_fetched_update_in_korean() {
        let (korean, _) = crate::locale::testing::drawn_in(true, || {
            fetched_status(&found(Some("2.1.0"), Some("2.1.0"), None)).0
        });
        assert_eq!(
            korean,
            "Sid 2.1.0 버전을 내려받고 검증을 마쳤습니다. Sid를 종료할 때 적용됩니다."
        );
    }

    #[test]
    fn a_direct_route_and_a_relay_route_each_have_their_agent() {
        assert!(agent_for(AppRoute::Direct, ANSWER_TIME).is_ok());
        let agent = agent_for(AppRoute::Relay(4000), ANSWER_TIME).expect("an agent");
        let proxy = agent.config().proxy().expect("the relay is the proxy");
        assert_eq!((proxy.host(), proxy.port()), ("127.0.0.1", 4000));
    }
}
