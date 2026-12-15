use std::{path::PathBuf, time::Duration};

use engine_cef::{PageReply, PageRequest};
use gpui::{AppContext as _, Context, Window};

use crate::{pages::Operation, window::BrowserWindow};

mod actions;
mod system;

use self::system::{license_file, open_system_settings};

impl BrowserWindow {
    pub(super) fn run_settings_operations(
        &mut self,
        operations: Vec<Operation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut clearing = Vec::new();
        for operation in operations {
            match operation {
                Operation::Account(command) => self.run_account_command(command),
                Operation::AccountShowRecovery => self.show_recovery_key(window, cx),
                Operation::AccountGoogle {
                    purpose,
                    provider,
                    server,
                    device_name,
                } => self.account_google(purpose, provider, server, device_name, window, cx),
                Operation::AccountJoinApprove(id) => self.approve_join_again(&id, window, cx),
                Operation::AccountDeletionConfirm => self.prompt_deletion(window, cx),
                Operation::AccountSyncNow => {
                    self.bring_chrome_again(window, cx);
                    self.sync_profile(true, window, cx)
                }
                Operation::AccountReceivedTab(id, open) => {
                    self.act_on_received_tab(&id, open, window, cx)
                }
                Operation::AccountOpenDeviceTabs(id) => {
                    self.open_other_device_tabs(&id, window, cx)
                }
                Operation::AccountSyncChoice(collection, on) => {
                    self.set_account_sync(collection, on)
                }
                Operation::AccountSyncEverything(everything) => {
                    self.set_account_sync_everything(everything)
                }
                Operation::Transfer(transfer) => self.transfer_profile(transfer, window, cx),
                Operation::ImportAgentFile { skill } => self.import_agent_file(skill, window, cx),
                Operation::ViewNote(id) => self.view_saved_note(id, window, cx),
                Operation::SetSecureDns(mode) => {
                    match self.engine.set_secure_dns(mode) {
                        Ok(()) => {
                            cx.global_mut::<crate::app::RuntimeSettings>()
                                .set_secure_dns(mode);
                            self.publish_internal_pages(cx);
                            self.internal_pages
                                .status("Secure DNS updated for Sid.", false);
                        }
                        Err(error) => self.internal_pages.status(error, true),
                    }
                    self.refresh_settings_page();
                }
                Operation::SetEnergySaver(mode) => {
                    if let Err(error) = self.engine.set_energy_saver(mode) {
                        self.internal_pages.status(error, true);
                    }
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::CheckForUpdates => self.check_release(window, cx),
                Operation::GoBackVersion => self.go_back_release(window, cx),
                Operation::OpenExtensions(page) => self.open_extensions(page, window, cx),
                Operation::UpdateShields => crate::app::shields::update_now(cx),
                Operation::EmailAlias(action) => self.run_alias(action, window, cx),
                Operation::IpProtection(action) => self.run_ip_protection(action, cx),
                Operation::CrashReport(action) => {
                    if !self.kind.is_private() {
                        if let Err(error) = crate::app::crash_reports::operate(action, cx) {
                            self.internal_pages.status(error, true);
                        }
                        self.publish_crash_reports(cx);
                    }
                }
                Operation::AskHistory(question) => self.ask_about_history(question, window, cx),
                Operation::ClearShieldReport => {
                    if let Some(profile) = self.profile_id {
                        crate::app::shields::clear_report(cx, profile);
                    }
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::SetShieldsEnabled(enabled) => {
                    crate::app::shields::change(cx, |rules| rules.enabled = enabled);
                }
                Operation::BlockShieldSite(site) => {
                    crate::app::shields::change(cx, |rules| rules.set_blocking(&site, true));
                }
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                Operation::SetCaptureExcluded(exclude) => {
                    #[cfg(target_os = "macos")]
                    let result = crate::app::capture::set_excluded(
                        exclude,
                        window.window_handle().window_id(),
                        cx,
                    );
                    #[cfg(target_os = "windows")]
                    let result = crate::app::capture::set_excluded(exclude, cx);
                    match &result {
                        Err(error) => self
                            .internal_pages
                            .status(format!("Could not change capture exclusion. {error}"), true),
                        Ok(0) => {}
                        #[cfg(target_os = "macos")]
                        Ok(kept) => self
                            .internal_pages
                            .status(crate::app::capture::kept_visible_message(*kept), true),
                        #[cfg(not(target_os = "macos"))]
                        Ok(_) => {}
                    }
                    self.publish_internal_pages(cx);
                    // The page was drawn with the switch as it was turned, and stays so. It is
                    // drawn again when something else is true: the change failed, windows could
                    // not be hidden, or a policy of the organization decides.
                    let decided = cx
                        .global::<crate::app::RuntimeSettings>()
                        .preferences()
                        .exclude_from_capture
                        != exclude;
                    if cfg!(target_os = "windows") || !matches!(result, Ok(0)) || decided {
                        self.refresh_settings_page();
                    }
                }
                Operation::ActivateSearch(entry) => {
                    self.activate_discovered_search(entry, window, cx)
                }
                Operation::AddDictionaryWord(word) => {
                    let added = self.engine.add_dictionary_word(&word);
                    self.internal_pages.status(
                        if added {
                            "Word sent to the browser’s dictionary."
                        } else {
                            "The browser’s dictionary is unavailable."
                        },
                        !added,
                    );
                    self.refresh_settings_page();
                }
                Operation::InstallCommand => self.install_user_command(window, cx),
                Operation::Service(action) => self.run_service(action, window, cx),
                Operation::Private(change) => self.update_private_data(change, window, cx),
                Operation::ChooseDownloads => self.choose_downloads(window, cx),
                Operation::Download(command, id) => self.run_download_command(command, id, cx),
                Operation::SetBlockAutoplay(enabled) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_block_autoplay(enabled);
                    self.internal_pages
                        .status("Autoplay changes when Sid starts again.", false);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::EndTask(id) => {
                    engine_cef::Engine::end_browser_task(id);
                    self.internal_pages
                        .set_tasks(engine_cef::Engine::browser_tasks());
                }
                Operation::Collections(edit) => self.edit_collections(edit, window, cx),
                Operation::Annotations(edit) => self.edit_annotations(edit, window, cx),
                Operation::WebApps(edit) => self.edit_web_apps(edit, false, cx),
                Operation::SetJsHeapLimit(megabytes) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_js_heap_limit(megabytes);
                    self.internal_pages.status(
                        "The script memory limit changes when Sid starts again.",
                        false,
                    );
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::SetRuntimeStyle(chrome) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_runtime_style(if chrome {
                            browser_core::RuntimeStyle::Chrome
                        } else {
                            browser_core::RuntimeStyle::Alloy
                        });
                    self.internal_pages
                        .status("Extensions change when Sid starts again.", false);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::PinExtension(id, pin) => {
                    let done = self.engine.set_extension_pinned(&id, pin);
                    if !done {
                        self.internal_pages
                            .status("Chromium would not change the toolbar's extensions.", true);
                    }
                    self.refresh_extensions(true);
                    self.refresh_settings_page();
                    cx.notify();
                }
                Operation::SetShortcut(name, keys) => {
                    let before = crate::shortcuts::current();
                    match crate::shortcuts::set(&name, &keys) {
                        Ok(()) => {
                            // At once, in Sid's windows and in pages: no restart.
                            crate::shortcuts::apply(&before, cx);
                            self.internal_pages
                                .status("The new shortcut works now, in pages too.", false)
                        }
                        Err(error) => self.internal_pages.status(error, true),
                    }
                    self.refresh_settings_page();
                }
                Operation::ResetKeyShortcuts => {
                    let before = crate::shortcuts::current();
                    match crate::shortcuts::reset() {
                        Ok(()) => {
                            crate::shortcuts::apply(&before, cx);
                            self.internal_pages
                                .status("Keyboard shortcuts are back to their defaults.", false)
                        }
                        Err(error) => self.internal_pages.status(error, true),
                    }
                    self.refresh_settings_page();
                }
                Operation::SetReduceMotion(enabled) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_reduce_motion(enabled);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                    cx.notify();
                }
                Operation::SetUiLanguage(language) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_ui_language(language);
                    self.internal_pages
                        .status("Sid’s language changes when Sid starts again.", false);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::RevealDownloads => {
                    let directory = self
                        .profile
                        .preferences
                        .downloads
                        .directory
                        .clone()
                        .or_else(dirs::download_dir);
                    self.reveal_settings_directory(directory, cx);
                }
                Operation::ImportProfile => self.show_import(window, cx),
                Operation::OpenProfile(id) => self.open_profile(Some(id), window, cx),
                Operation::EditProfile(id) => self.show_profile_picker(
                    crate::profile_picker::PickerMode::Rename(id),
                    window,
                    cx,
                ),
                Operation::AddProfile => {
                    self.show_profile_picker(crate::profile_picker::PickerMode::Add, window, cx)
                }
                Operation::ExportBookmarks => self.export_bookmarks(cx),
                Operation::Bookmarks(edit) => self.edit_bookmark_folders(edit, cx),
                Operation::Control(action) => self.run_control_action(action, cx),
                Operation::Tor(action) => crate::app::tor::act(action, cx),
                Operation::Routine(action) => {
                    use crate::pages::RoutineAction;
                    match action {
                        RoutineAction::Replay(id) => self.replay_routine(&id, window, cx),
                        RoutineAction::Prompt(id) => self.routine_as_prompt(&id, window, cx),
                        RoutineAction::StopReplay => self.stop_replay(cx),
                    }
                }
                Operation::Schedule(action) => {
                    use crate::pages::ScheduleAction;
                    if let Some(profile) = self.profile_id {
                        match action {
                            ScheduleAction::RunNow(id) => {
                                crate::app::schedules::request_run(cx, profile, &id);
                            }
                            ScheduleAction::Decide(id, allow) => {
                                crate::app::schedules::decide(cx, profile, &id, allow);
                            }
                            ScheduleAction::Stop(run) => {
                                crate::app::schedules::stop(cx, profile, &run);
                            }
                        }
                    }
                }
                Operation::Password(action) => self.run_password_action(action, window, cx),
                Operation::RevealLicenses => match license_file() {
                    Some(file) => cx.reveal_path(&file),
                    None => {
                        self.internal_pages
                            .status("This build of Sid has no license files beside it.", true);
                        self.refresh_settings_page();
                    }
                },
                Operation::RevealEngineLog => {
                    let path = crate::app::engine_log_path(cx);
                    if path.is_file() {
                        cx.reveal_path(&path);
                    } else {
                        self.reveal_settings_directory(path.parent().map(PathBuf::from), cx);
                    }
                }
                Operation::RevealProfile => {
                    let directory = self
                        .session_file
                        .as_ref()
                        .and_then(|path| path.parent())
                        .map(PathBuf::from);
                    self.reveal_settings_directory(directory, cx);
                }
                Operation::OpenDefaultApps => self.make_default_browser(window, cx),
                Operation::OpenIncognito => {
                    self.open_new_window(self.kind.incognito(), window, cx);
                }
                Operation::SetWebRisk(key) => self.set_web_risk(key, window, cx),
                Operation::OpenCertificateManager => {
                    let exclude = cx
                        .global::<crate::app::RuntimeSettings>()
                        .preferences()
                        .exclude_from_capture;
                    if let Err(error) = self.engine.open_certificate_manager(exclude) {
                        self.internal_pages.status(
                            format!("Could not open the certificate manager. {error}"),
                            true,
                        );
                        self.refresh_settings_page();
                    }
                }
                Operation::OpenNetworkSettings => open_system_settings(false, cx),
                Operation::OpenSystemPane(address) => cx.open_url(address),
                Operation::SetBackgroundApps(enabled) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_background_apps(enabled);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::SetGraphicsAcceleration(enabled) => {
                    cx.global_mut::<crate::app::RuntimeSettings>()
                        .set_graphics_acceleration(enabled);
                    self.publish_internal_pages(cx);
                    cx.refresh_windows();
                }
                Operation::DeleteDiary(day) => {
                    self.profile.diary.retain(|entry| entry.day != day);
                    self.save_profile();
                    self.publish_internal_pages(cx);
                }
                Operation::ResetShortcuts => {
                    self.profile.shortcuts.clear();
                    self.save_profile();
                    self.internal_pages
                        .status("Start page shortcuts reset.", false);
                    self.refresh_settings_page();
                }
                Operation::ClearHistory(since) => {
                    self.profile.clear_history(since);
                    self.clear_history_index(since, false, window, cx);
                    self.save_profile();
                    self.internal_pages
                        .status("Selected browser data cleared.", false);
                    self.publish_internal_pages(cx);
                    self.refresh_settings_page();
                }
                Operation::ClearHistoryText => self.clear_history_index(None, true, window, cx),
                Operation::ClearDownloads(since) => {
                    self.engine.clear_download_history(since);
                    self.internal_pages
                        .status("Selected browser data cleared.", false);
                }
                Operation::ClearCookies(None) => {
                    clearing.push(self.engine.clear_web_data(PageRequest::ClearCookies))
                }
                Operation::ClearCookies(Some(since)) => {
                    clearing.push(self.engine.clear_cookies_since(since))
                }
                Operation::ClearCache => clearing.push(self.engine.clear_http_cache()),
                Operation::ClearSite(origin) => {
                    clearing.push(self.engine.clear_web_data(PageRequest::ClearOrigin(origin)))
                }
            }
        }
        if !clearing.is_empty() {
            self.finish_clearing(clearing, window, cx);
        }
    }
}
