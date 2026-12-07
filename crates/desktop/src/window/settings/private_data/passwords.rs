//! Saved passwords copied, shown, exported and imported from the settings page. Copying,
//! showing and exporting ask for Touch ID or the Mac password first, and read the passwords
//! only after that passes. A copied password leaves the clipboard after a minute.

use std::{path::PathBuf, time::Duration};

use gpui::{
    AppContext as _, AsyncWindowContext, ClipboardItem, Context, PathPromptOptions, PromptLevel,
    Timer, WeakEntity, Window,
};

use crate::{
    private_data::{
        Change, Login, Record, RecordKind, Store, confirm_password_access, password_csv,
        read_password_csv,
    },
    window::BrowserWindow,
};

/// How long a copied password stays on the clipboard.
const ON_CLIPBOARD: Duration = Duration::from_secs(60);

/// A button of the saved sign-ins.
pub(crate) enum PasswordAction {
    Copy(String),
    /// Copies the verification code a sign-in makes now.
    CopyCode(String),
    Show(String),
    Export,
    Import,
    /// Looks the saved passwords up in Have I Been Pwned.
    CheckBreaches,
}

impl BrowserWindow {
    pub(in crate::window::settings) fn run_password_action(
        &mut self,
        action: PasswordAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.private_store() else {
            return;
        };
        match action {
            PasswordAction::Copy(id) => {
                cx.spawn_in(window, async move |view, cx| {
                    let Some(login) =
                        checked_login(store, id, "copy a saved password", &view, cx).await
                    else {
                        return;
                    };
                    let copied = login.password.clone();
                    let _ = view.update_in(cx, |browser, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                        browser.internal_pages.status(
                            "Password copied. It leaves the clipboard in a minute.",
                            false,
                        );
                        browser.refresh_settings_page();
                    });
                    Timer::after(ON_CLIPBOARD).await;
                    let _ = view.update_in(cx, |_, _, cx| {
                        let still = cx
                            .read_from_clipboard()
                            .and_then(|item| item.text())
                            .is_some_and(|text| text == copied);
                        if still {
                            cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                        }
                    });
                })
                .detach();
            }
            PasswordAction::CopyCode(id) => {
                cx.spawn_in(window, async move |view, cx| {
                    let Some(login) =
                        checked_login(store, id, "copy a verification code", &view, cx).await
                    else {
                        return;
                    };
                    let Some(code) = login
                        .totp
                        .as_deref()
                        .and_then(crate::private_data::CodeGenerator::parse)
                        .map(|generator| generator.code())
                    else {
                        report(
                            &view,
                            cx,
                            "This sign-in makes no verification codes.".into(),
                            true,
                        );
                        return;
                    };
                    let _ = view.update_in(cx, |browser, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(code));
                        browser
                            .internal_pages
                            .status("Verification code copied.", false);
                        browser.refresh_settings_page();
                    });
                })
                .detach();
            }
            PasswordAction::Show(id) => {
                cx.spawn_in(window, async move |view, cx| {
                    let Some(login) =
                        checked_login(store, id, "show a saved password", &view, cx).await
                    else {
                        return;
                    };
                    let user = if login.username.is_empty() {
                        "no username".to_owned()
                    } else {
                        login.username.clone()
                    };
                    let title = format!("{} ({user})", login.origin.trim_start_matches("https://"));
                    let _ = view.update_in(cx, |_, window, cx| {
                        drop(window.prompt(
                            PromptLevel::Info,
                            &title,
                            Some(&login.password),
                            &["Done"],
                            cx,
                        ));
                    });
                })
                .detach();
            }
            PasswordAction::CheckBreaches => self.check_breaches(store, window, cx),
            PasswordAction::Export => self.export_passwords(store, window, cx),
            PasswordAction::Import => self.import_passwords(store, window, cx),
        }
    }

    fn check_breaches(&mut self, store: Store, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.network_route(cx);
        if let Some(refusal) = route.refusal() {
            self.internal_pages.status(refusal, true);
            self.refresh_settings_page();
            return;
        }
        let agent = match route.agent(Duration::from_secs(20)) {
            Ok(agent) => agent,
            Err(error) => {
                self.internal_pages.status(error, true);
                self.refresh_settings_page();
                return;
            }
        };
        self.internal_pages
            .status("Checking saved passwords against known breaches…", false);
        self.refresh_settings_page();
        cx.spawn_in(window, async move |view, cx| {
            let checked = cx
                .background_spawn(async move {
                    let logins = saved_logins(&store)?;
                    let passwords: Vec<String> =
                        logins.iter().map(|login| login.password.clone()).collect();
                    let found = crate::private_data::check_breaches(&agent, &passwords)?;
                    Ok::<_, String>((found, passwords.len(), store.update(Change::Refresh)?))
                })
                .await;
            match checked {
                Ok((found, total, rows)) => {
                    let _ = view.update_in(cx, |browser, _, _| {
                        browser.internal_pages.update_private_rows(rows);
                    });
                    let text = match found {
                        0 => format!("None of the {total} saved passwords is in a known breach."),
                        1 => "1 saved password is in a known breach: change it on its site.".into(),
                        found => format!(
                            "{found} saved passwords are in known breaches: change them on their sites."
                        ),
                    };
                    report(&view, cx, text, found > 0);
                }
                Err(error) => report(&view, cx, error, true),
            }
        })
        .detach();
    }

    fn export_passwords(&mut self, store: Store, window: &mut Window, cx: &mut Context<Self>) {
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        cx.spawn_in(window, async move |view, cx| {
            if let Err(error) = confirm_password_access("export saved passwords").await {
                report(&view, cx, error, true);
                return;
            }
            let Ok(chosen) = view.update(cx, |_, cx| {
                cx.prompt_for_new_path(&folder, Some("Sid passwords.csv"))
            }) else {
                return;
            };
            let Ok(Ok(Some(path))) = chosen.await else {
                return;
            };
            let written = cx
                .background_spawn(async move {
                    let text = password_csv(&saved_logins(&store)?);
                    write_private(&path, &text)
                        .map(|()| path)
                        .map_err(|error| format!("The passwords could not be exported: {error}"))
                })
                .await;
            match written {
                Ok(path) => report(
                    &view,
                    cx,
                    format!(
                        "Passwords exported to {}. The file is not encrypted: delete it once it is imported.",
                        path.display()
                    ),
                    false,
                ),
                Err(error) => report(&view, cx, error, true),
            }
        })
        .detach();
    }

    fn import_passwords(&mut self, store: Store, window: &mut Window, cx: &mut Context<Self>) {
        let chooser = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::locale::t("Import Passwords").into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(mut paths))) = chooser.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let imported = cx
                .background_spawn(async move { import_file(&store, &path) })
                .await;
            match imported {
                Ok((rows, message)) => {
                    let _ = view.update_in(cx, |browser, _, _| {
                        browser.internal_pages.update_private_rows(rows);
                    });
                    report(&view, cx, message, false);
                }
                Err(error) => report(&view, cx, error, true),
            }
        })
        .detach();
    }
}

/// The saved sign-in `id`, read after the person passed the check.
async fn checked_login(
    store: Store,
    id: String,
    reason: &str,
    view: &WeakEntity<BrowserWindow>,
    cx: &mut AsyncWindowContext,
) -> Option<Login> {
    if let Err(error) = confirm_password_access(reason).await {
        report(view, cx, error, true);
        return None;
    }
    match cx.background_spawn(async move { store.entry(&id) }).await {
        Ok(Some(Record::Login(login))) => Some(login),
        Ok(_) => {
            report(view, cx, "That sign-in is no longer saved.".into(), true);
            None
        }
        Err(error) => {
            report(view, cx, error, true);
            None
        }
    }
}

fn report(
    view: &WeakEntity<BrowserWindow>,
    cx: &mut AsyncWindowContext,
    text: String,
    error: bool,
) {
    let _ = view.update_in(cx, |browser, _, _| {
        browser.internal_pages.status(text, error);
        browser.refresh_settings_page();
    });
}

fn saved_logins(store: &Store) -> Result<Vec<Login>, String> {
    let mut logins = Vec::new();
    for summary in store.summaries()? {
        if summary.kind != RecordKind::Login {
            continue;
        }
        if let Some(Record::Login(login)) = store.entry(&summary.id)? {
            logins.push(login);
        }
    }
    Ok(logins)
}

/// Saves the file's sign-ins that are not saved yet, and says what was done.
fn import_file(
    store: &Store,
    path: &std::path::Path,
) -> Result<(Vec<crate::private_data::Summary>, String), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("The file could not be read: {error}"))?;
    let summaries = store.summaries()?;
    let saved: Vec<(String, String)> = summaries
        .iter()
        .filter(|summary| summary.kind == RecordKind::Login)
        .map(|summary| (summary.title.clone(), summary.detail.clone()))
        .collect();
    let import = read_password_csv(&text, &saved)?;
    let added = import.logins.len();
    let mut rows = summaries;
    for login in import.logins {
        rows = store.update(Change::Save {
            id: None,
            record: Record::Login(login),
        })?;
    }
    let mut message = format!(
        "Imported {added} sign-in{}.",
        if added == 1 { "" } else { "s" }
    );
    if import.already_saved > 0 {
        message.push_str(&format!(" {} already saved.", import.already_saved));
    }
    if import.skipped > 0 {
        message.push_str(&format!(
            " {} left out: no HTTPS site or no password.",
            import.skipped
        ));
    }
    Ok((rows, message))
}

/// Writes a file only its owner can read.
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // A file chosen to be replaced keeps its old permissions otherwise.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::write_private;

    #[test]
    #[cfg(unix)]
    fn an_export_only_its_owner_can_read() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = std::env::temp_dir().join(format!("sid-export-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("passwords.csv");
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, "name,url,username,password,note\n").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(mode & 0o777, 0o600);
    }
}
