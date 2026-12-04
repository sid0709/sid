use std::{path::PathBuf, time::Duration};

use engine_cef::{PageReply, PageRequest};
use gpui::{AppContext as _, Context, PathPromptOptions, Window};

use crate::{pages::Operation, window::BrowserWindow};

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
                Operation::CheckForUpdates => self.check_release(window, cx),
                Operation::InstallCommand => self.install_user_command(window, cx),
                Operation::Service(action) => self.run_service(action, window, cx),
                Operation::Private(change) => self.update_private_data(change, window, cx),
                Operation::ChooseDownloads => self.choose_downloads(window, cx),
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
                Operation::RevealProfile => {
                    let directory = self
                        .session_file
                        .as_ref()
                        .and_then(|path| path.parent())
                        .map(PathBuf::from);
                    self.reveal_settings_directory(directory, cx);
                }
                Operation::OpenDefaultApps => open_system_settings(true, cx),
                Operation::OpenNetworkSettings => open_system_settings(false, cx),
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
                Operation::ClearDownloads => {
                    self.engine.clear_download_history();
                    self.internal_pages
                        .status("Download history cleared.", false);
                }
                Operation::ClearCookies => {
                    clearing.push(self.engine.clear_web_data(PageRequest::ClearCookies))
                }
                Operation::ClearCache => {
                    clearing.push(self.engine.clear_web_data(PageRequest::ClearCache))
                }
                Operation::ClearSite(origin) => {
                    clearing.push(self.engine.clear_web_data(PageRequest::ClearOrigin(origin)))
                }
            }
        }
        if !clearing.is_empty() {
            self.finish_clearing(clearing, window, cx);
        }
    }

    fn choose_downloads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chooser = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose download folder".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(mut paths))) = chooser.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let _ = view.update_in(cx, |browser, _, cx| {
                if path.to_str().is_some() {
                    browser.profile.preferences.downloads.directory = Some(path);
                    browser
                        .engine
                        .set_download_preferences(&browser.profile.preferences.downloads);
                    browser.save_profile();
                    browser.publish_internal_pages(cx);
                } else {
                    browser
                        .internal_pages
                        .status("Choose a folder with a Unicode path.", true);
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    fn reveal_settings_directory(&self, directory: Option<PathBuf>, cx: &mut Context<Self>) {
        if let Some(path) = directory.filter(|path| path.is_dir()) {
            cx.reveal_path(&path);
        } else {
            self.internal_pages
                .status("This folder is unavailable.", true);
            self.refresh_settings_page();
        }
    }

    fn finish_clearing(
        &self,
        clearing: Vec<std::sync::mpsc::Receiver<PageReply>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let work = cx.background_spawn(async move {
            clearing
                .into_iter()
                .map(|request| {
                    request
                        .recv_timeout(Duration::from_secs(5))
                        .map_err(|_| "Chromium did not finish clearing the selected data.".into())
                        .and_then(|result| result)
                })
                .find_map(Result::err)
        });
        cx.spawn_in(window, async move |view, cx| {
            let error = work.await;
            let _ = view.update_in(cx, |browser, _, _| {
                if let Some(error) = error {
                    browser.internal_pages.status(error, true);
                } else {
                    browser
                        .internal_pages
                        .status("Selected browser data cleared.", false);
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }
}

#[cfg(target_os = "macos")]
fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    let page = if default_browser {
        "x-apple.systempreferences:com.apple.Desktop-Settings.extension"
    } else {
        "x-apple.systempreferences:com.apple.Network-Settings.extension"
    };
    cx.open_url(page);
}

#[cfg(target_os = "windows")]
fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    cx.open_url(if default_browser {
        "ms-settings:defaultapps"
    } else {
        "ms-settings:network-proxy"
    });
}

#[cfg(target_os = "linux")]
fn open_system_settings(default_browser: bool, cx: &gpui::App) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (control, panel) = if desktop.contains("kde") {
        (
            "systemsettings",
            if default_browser {
                "kcm_componentchooser"
            } else {
                "kcm_proxy"
            },
        )
    } else {
        (
            "gnome-control-center",
            if default_browser {
                "default-apps"
            } else {
                "network"
            },
        )
    };
    cx.spawn(async move |cx| {
        let result = cx
            .background_spawn(
                async move { std::process::Command::new(control).arg(panel).status() },
            )
            .await;
        if let Err(error) = result {
            eprintln!("Sid: could not open system settings: {error}");
        }
    })
    .detach();
}
