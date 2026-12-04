use gpui::{AppContext as _, Context, PromptLevel, Window};
use semver::Version;
use serde_json::Value;

use crate::window::BrowserWindow;

const RELEASES: &str = "https://github.com/sid0709/sid/releases";

impl BrowserWindow {
    pub(super) fn check_release(&self, window: &mut Window, cx: &mut Context<Self>) {
        let check = cx.background_spawn(async { latest_release() });
        cx.spawn_in(window, async move |view, cx| {
            let result = check.await;
            let answer = view
                .update_in(cx, |browser, window, cx| match result {
                    Ok(Some(version)) => {
                        let message = format!("Sid {version} is available.");
                        Some(window.prompt(
                            PromptLevel::Info,
                            &message,
                            None,
                            &["Close", "Open releases"],
                            cx,
                        ))
                    }
                    Ok(None) => {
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
            if let Some(answer) = answer
                && answer.await == Ok(1)
            {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.open_url(RELEASES.into(), true, window, cx)
                });
            }
        })
        .detach();
    }
}

fn latest_release() -> Result<Option<Version>, String> {
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|_| "Could not read this build’s version.")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(12)))
        .max_redirects(0)
        .build()
        .into();
    let response = agent
        .get("https://api.github.com/repos/sid0709/sid/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Sid")
        .call();
    let mut response = match response {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(_) => return Err("Could not check GitHub for a Sid update.".into()),
    };
    let release: Value =
        serde_json::from_reader(response.body_mut().with_config().limit(1_000_000).reader())
            .map_err(|_| "GitHub returned an invalid release.")?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or("GitHub did not return a release version.")?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))
        .map_err(|_| "The published release has an invalid version.")?;
    Ok((version > current).then_some(version))
}
