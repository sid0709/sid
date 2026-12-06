use browser_core::{ImportMode, ProfileTransfer, TransferCounts};
use gpui::{AppContext as _, Context, PathPromptOptions, PromptLevel, Window};

use crate::{
    locale::{phrase, t},
    pages::Transfer,
    profile_transfer,
    window::BrowserWindow,
};

/// What a transfer's background work brought back.
enum Outcome {
    /// The copy is written.
    Saved,
    /// What a sync ended with: the library of this profile and the server's, merged.
    Synced(ProfileTransfer),
    /// An archive a person opened, and what they asked to do with it.
    Opened(ProfileTransfer, ImportMode),
}

impl BrowserWindow {
    pub(super) fn transfer_profile(
        &self,
        action: Transfer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() && matches!(action, Transfer::Import(..)) {
            self.internal_pages.status(
                "A private window does not keep what it is given. Import in a regular window.",
                true,
            );
            self.refresh_settings_page();
            return;
        }
        let mut profile = ProfileTransfer::capture(&self.profile);
        // A private window's settings are not the profile's, so its copy has none.
        let with_settings = !self.kind.is_private() && matches!(action, Transfer::Export(_));
        if with_settings {
            profile = profile.with_settings(&self.profile, crate::shortcuts::current());
        }
        let picker = match action {
            Transfer::Export(_) => {
                let dir = dirs::document_dir()
                    .or_else(dirs::home_dir)
                    .unwrap_or_else(std::env::temp_dir);
                let picker = cx.prompt_for_new_path(&dir, Some("Sid.profile"));
                Some(cx.spawn(async move |_, _| picker.await.ok()?.ok().flatten()))
            }
            Transfer::Import(..) => {
                let picker = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(t("Open Sid profile archive").into()),
                });
                Some(cx.spawn(async move |_, _| picker.await.ok()?.ok().flatten()?.pop()))
            }
            Transfer::Sync(..) => None,
        };
        cx.spawn_in(window, async move |view, cx| {
            let file = match picker {
                Some(picker) => {
                    let Some(path) = picker.await else {
                        return;
                    };
                    Some(path)
                }
                None => None,
            };
            let result = cx
                .background_spawn(async move {
                    match (action, file) {
                        (Transfer::Export(passphrase), Some(path)) => {
                            profile_transfer::save(&path, &profile, &passphrase)
                                .map(|()| Outcome::Saved)
                        }
                        (Transfer::Import(passphrase, mode), Some(path)) => {
                            profile_transfer::load(&path, &passphrase)
                                .map(|archive| Outcome::Opened(archive, mode))
                        }
                        (Transfer::Sync(remote, passphrase), _) => {
                            profile_transfer::synchronize(remote, profile, &passphrase)
                                .map(Outcome::Synced)
                        }
                        _ => Err("Choose a profile archive.".into()),
                    }
                })
                .await;
            let (archive, mode) = match result {
                Ok(Outcome::Opened(archive, mode)) => (archive, mode),
                other => {
                    let _ = view.update_in(cx, |browser, _, cx| {
                        match other {
                            Ok(Outcome::Synced(merged)) => {
                                merged.apply(&mut browser.profile);
                                browser.save_profile();
                                browser.publish_internal_pages(cx);
                                browser.internal_pages.status("Profile data merged.", false);
                            }
                            Ok(_) => browser.internal_pages.status(
                                if with_settings {
                                    "Encrypted copy saved with bookmarks, history, reading list, shortcuts and settings. Cookies, saved passwords, cards and the Vault are not in it."
                                } else {
                                    "Encrypted copy saved with bookmarks, history, reading list and shortcuts. A private window has no settings of its own to export."
                                },
                                false,
                            ),
                            Err(error) => browser.internal_pages.status(error, true),
                        }
                        browser.refresh_settings_page();
                    });
                    return;
                }
            };
            // Replacing is the one thing here that takes data away, so it asks first, saying
            // what it takes and what it puts in its place.
            if mode == ImportMode::Replace {
                let asked = view.update_in(cx, |browser, window, cx| {
                    let detail = replace_detail(
                        ProfileTransfer::capture(&browser.profile).counts(),
                        &archive,
                    );
                    // Cancel comes first: it is what a key press chooses.
                    window.prompt(
                        PromptLevel::Warning,
                        t("Replace this profile’s data?"),
                        Some(&detail),
                        &[t("Cancel"), t("Replace")],
                        cx,
                    )
                });
                let Ok(asked) = asked else {
                    return;
                };
                if !matches!(asked.await, Ok(1)) {
                    let _ = view.update_in(cx, |browser, _, _| {
                        browser
                            .internal_pages
                            .status("Nothing was imported. This profile is as it was.", false);
                        browser.refresh_settings_page();
                    });
                    return;
                }
            }
            let _ = view.update_in(cx, |browser, _, cx| {
                browser.finish_import(&archive, mode, cx);
            });
        })
        .detach();
    }

    /// Brings an opened archive into this window's profile, saves it, and says what it did.
    /// The profile changes all at once or not at all.
    fn finish_import(
        &mut self,
        archive: &ProfileTransfer,
        mode: ImportMode,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.profile.clone();
        if let Err(error) = archive.import(&mut next, mode) {
            self.internal_pages.status(error, true);
            self.refresh_settings_page();
            return;
        }
        // A fingerprint protection level can come with a copy and its seed never does: this
        // profile makes its own.
        next.preferences.web.ensure_fingerprint_seed(|| {
            let mut bytes = [0u8; 8];
            getrandom::fill(&mut bytes).ok().map(|()| bytes)
        });
        // The pages' rules reach the engine as the settings pages send them; `save_profile`
        // sends the rest, which it reads back from the saved profile.
        if next.site_preferences != self.profile.site_preferences {
            self.engine.set_site_preferences(&next.site_preferences);
        }
        let old_theme = self.profile.theme;
        self.profile = next;
        self.save_profile();
        if self.profile.theme != old_theme {
            self.engine.set_internal_appearance(self.is_light());
        }
        let keys = restore_keys(archive, mode);
        self.publish_internal_pages(cx);
        self.internal_pages
            .status(import_report(archive, mode, keys), false);
        self.refresh_settings_page();
        cx.notify();
    }
}

/// The keys the person gave the browser's commands, from an archive. They are the app's, so
/// they are not part of the profile that changed; they take effect when Sid starts again.
/// Returns whether any changed.
fn restore_keys(archive: &ProfileTransfer, mode: ImportMode) -> bool {
    use crate::shortcuts;
    let mut changed = false;
    // An archive without settings says nothing about keys, so a replace leaves them.
    if mode == ImportMode::Replace && archive.has_settings() {
        changed = !shortcuts::current().is_empty();
        let _ = shortcuts::reset();
    }
    let kept = shortcuts::current();
    for (command, keys) in archive.key_shortcuts() {
        // A merge keeps the keys this computer already has for a command.
        if mode == ImportMode::Merge && kept.contains_key(command) {
            continue;
        }
        changed |= shortcuts::set(command, keys).is_ok();
    }
    changed
}

fn import_report(archive: &ProfileTransfer, mode: ImportMode, keys: bool) -> String {
    let mut report = match (mode, archive.has_settings()) {
        (ImportMode::Merge, true) => {
            "The copy was merged into this profile. Settings you had already changed were kept."
        }
        (ImportMode::Merge, false) => {
            "The copy’s bookmarks, history, reading list and shortcuts were merged into this profile. The copy has no settings, so yours are as they were."
        }
        (ImportMode::Replace, true) => "This profile now has the copy’s data and settings.",
        (ImportMode::Replace, false) => {
            "This profile’s bookmarks, history, reading list and shortcuts were replaced by the copy’s. The copy has no settings, so yours are as they were."
        }
    }
    .to_owned();
    if keys {
        report.push_str(" Keyboard shortcuts apply the next time Sid starts.");
    }
    report
}

/// What the question before a replace says: what the copy has, and what it takes the place of.
fn replace_detail(profile: TransferCounts, archive: &ProfileTransfer) -> String {
    fn counts(counts: TransferCounts) -> String {
        let TransferCounts {
            bookmarks,
            history,
            reading_list,
            shortcuts,
        } = counts;
        phrase(
            "{} bookmarks, {} history pages, {} reading list pages and {} start page shortcuts",
            &[&bookmarks, &history, &reading_list, &shortcuts],
        )
    }
    let settings = if archive.has_settings() {
        t("Its settings and keyboard shortcuts replace this profile’s too.")
    } else {
        t("It has no settings, so this profile’s settings stay.")
    };
    phrase(
        "The copy has {}.\n\nThis profile’s {} will be removed. {}\n\nCookies and saved passwords are kept. This cannot be undone.",
        &[&counts(archive.counts()), &counts(profile), &settings],
    )
}
