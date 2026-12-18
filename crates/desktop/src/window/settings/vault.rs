//! The window's side of the Memory Vault: it keeps the profile's vault, shows it on the settings
//! pages as it changes, and does what those pages ask of it.

use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};

use gpui::{Context, Entity, PathPromptOptions, Subscription, Window};
use memory_vault::Store;
use serde_json::{Value, json};

use crate::{
    agent_settings::AgentHub,
    app,
    vault::{self as vaults, Asked, Kit, Other, ProfileVault, Request},
    window::BrowserWindow,
};

/// The window's hold on its profile's vault, and the page requests it has yet to answer.
pub(crate) struct VaultWatch {
    vault: Entity<ProfileVault>,
    taken: Vec<(String, u64)>,
    _changes: Subscription,
}

impl BrowserWindow {
    /// The vault of the window's profile, opened and watched the first time. Guest and Incognito
    /// windows have none.
    pub(crate) fn profile_vault(&mut self, cx: &mut Context<Self>) -> Option<Entity<ProfileVault>> {
        if let Some(watch) = &self.vault {
            return Some(watch.vault.clone());
        }
        self.profile_id?;
        let folder = self.session_file.as_ref()?.parent()?.to_path_buf();
        let vault = vaults::of(&folder, cx);
        let changes = cx.observe(&vault, |browser, _, cx| browser.show_vault(cx));
        self.vault = Some(VaultWatch {
            vault: vault.clone(),
            taken: Vec::new(),
            _changes: changes,
        });
        Some(vault)
    }

    /// Whether the window has a vault.
    pub(crate) fn keeps_vault(&self) -> bool {
        self.profile_id.is_some() && self.session_file.is_some()
    }

    /// What a run starting now takes of the profile's vault. It arrives once the vault is read; a
    /// window with no vault hands out an empty one.
    pub(crate) fn vault_kit(&mut self, cx: &mut Context<Self>) -> mpsc::Receiver<Kit> {
        let (run, kit) = mpsc::channel();
        match self.profile_vault(cx) {
            Some(vault) => vault.update(cx, |vault, cx| vault.hand_out(run, cx)),
            None => {
                let _ = run.send(Kit::default());
            }
        }
        kit
    }

    /// Hands the vault as it is to the settings pages: the next one drawn, and the ones open.
    pub(crate) fn show_vault(&mut self, cx: &mut Context<Self>) {
        let Some(watch) = &mut self.vault else {
            return;
        };
        let vault = watch.vault.clone();
        let taken = std::mem::take(&mut watch.taken);
        self.refresh_agent_memories(cx);
        let others = self.other_vaults(cx);
        let state = vaults::view(vault.read(cx).store(), &self.profile_name(cx), &others);
        self.internal_pages
            .set_vault(Some(Arc::from(state.to_string())));
        self.tell_vault_pages(&json!({ "state": state, "taken": taken }));
        // Settings drawn in GPUI draws the vault from the same state.
        cx.notify();
    }

    /// A request of Memory Vault drawn in GPUI, answered as a page's is.
    pub(crate) fn vault_request(
        &mut self,
        request: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = Asked {
            page: "native".into(),
            number: 0,
            request,
        };
        self.answer_vault_page(asked, window, cx);
        cx.notify();
    }

    /// Imports into the vault what was dropped on Memory Vault drawn in GPUI.
    pub(crate) fn import_into_vault(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if let Some(vault) = self.profile_vault(cx) {
            change(&vault, cx, |store| store.import(&paths));
        }
    }

    /// A note of the vault as its editor shows it: its name, its words (none for a private one),
    /// whether it is private, and whether its value is kept in the Keychain.
    pub(crate) fn vault_note(
        &self,
        id: &str,
        cx: &gpui::App,
    ) -> Option<(String, String, bool, bool)> {
        let store = self.vault.as_ref()?.vault.read(cx).store();
        let note = store.book().entry(id).filter(|entry| entry.is_note())?;
        let text = if note.private {
            String::new()
        } else {
            note.text.clone()
        };
        Some((
            note.path.clone(),
            text,
            note.private,
            store.has_secret(&note.id),
        ))
    }

    pub(crate) fn answer_vault_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Memory Vault drawn in GPUI opens the vault, as its page does when it is shown.
        let shown = matches!(
            self.native_settings(),
            Some(crate::viewport::native_settings::Shown::Section(
                crate::viewport::native_settings::Section::Memory
            ))
        );
        if shown
            && self
                .internal_pages
                .with_snapshot(|snap| snap.vault.is_none())
        {
            self.vault_request(Request::Shown, window, cx);
            self.show_vault(cx);
        }
        for asked in self.internal_pages.take_vault_requests() {
            self.answer_vault_page(asked, window, cx);
        }
    }

    fn answer_vault_page(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.profile_vault(cx) else {
            return;
        };
        let Asked {
            page,
            number,
            request,
        } = asked;
        match request {
            Request::Shown => {
                vault.update(cx, |vault, cx| {
                    vault.look_back(cx);
                    vault.move_notes();
                    cx.notify();
                });
                if let Some(hub) = cx.try_global::<AgentHub>() {
                    hub.refresh_catalog(false);
                }
            }
            Request::AddNote {
                request,
                name,
                text,
                private,
            } => {
                let saved = vault.update(cx, |vault, cx| {
                    vault.change(cx, |store| store.add_note(&name, &text, private))
                });
                self.tell_vault_pages(
                    &json!({ "page": page, "saved": { "request": request, "ok": saved } }),
                );
            }
            Request::UpdateNote {
                request,
                id,
                name,
                text,
            } => {
                let saved = vault.update(cx, |vault, cx| {
                    vault.change(cx, |store| store.update_note(&id, &name, text.as_deref()))
                });
                self.tell_vault_pages(
                    &json!({ "page": page, "saved": { "request": request, "ok": saved } }),
                );
            }
            Request::ReadNote { request, id } => {
                let store = vault.read(cx).store();
                if let Some(note) = store.book().entry(&id).filter(|entry| entry.is_note()) {
                    let text = if note.private { "" } else { &note.text };
                    let note = json!({
                        "request": request,
                        "id": note.id,
                        "name": note.path,
                        "text": text,
                        "private": note.private,
                        "keeps": store.has_secret(&note.id),
                    });
                    self.tell_vault_pages(&json!({ "page": page, "note": note }));
                }
            }
            Request::Open(id) => {
                if let Some(file) = vault_file(&vault, &id, cx) {
                    cx.open_with_system(&file);
                }
            }
            Request::Reveal(id) => {
                if let Some(file) = vault_file(&vault, &id, cx) {
                    cx.reveal_path(&file);
                }
            }
            Request::Choose { folders } => {
                self.choose_for_vault(vault.clone(), folders, window, cx)
            }
            Request::Dropped => {
                let files = self.engine.take_dropped_files();
                change(&vault, cx, |store| store.import(&files));
            }
            Request::CopyProfile(id) => self.copy_vault_of(id, &vault, cx),
            Request::Memo { id, memo } => change(&vault, cx, |store| store.set_memo(&id, &memo)),
            Request::Star(id) => change(&vault, cx, |store| store.toggle_star(&id)),
            Request::Lock(id) => change(&vault, cx, |store| store.toggle_lock(&id)),
            Request::AnalyzeAll => change(&vault, cx, |store| store.describe_all()),
            Request::AnalyzeAgain(id) => change(&vault, cx, |store| store.describe_again(&id)),
            Request::Remove(id) => change(&vault, cx, |store| store.remove(&id)),
            Request::RemoveFolder(key) => change(&vault, cx, |store| store.remove_folder(&key)),
            Request::ConfirmImport => change(&vault, cx, |store| store.confirm_pending_import()),
            Request::CancelImport => change(&vault, cx, |store| store.cancel_pending_import()),
            Request::ConfirmAnalyze => change(&vault, cx, |store| store.confirm_pending_describe()),
            Request::CancelAnalyze => change(&vault, cx, |store| store.cancel_pending_describe()),
            Request::Stop => change(&vault, cx, |store| store.cancel_activity()),
            Request::DismissReport => change(&vault, cx, |store| store.dismiss_report()),
            Request::DismissNotice => change(&vault, cx, |store| store.dismiss_notice()),
        }
        // The page waits for its request to be taken before it sends the next.
        if let Some(watch) = &mut self.vault {
            watch.taken.push((page, number));
        }
        vault.update(cx, |_, cx| cx.notify());
    }

    fn choose_for_vault(
        &mut self,
        vault: Entity<ProfileVault>,
        folders: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some(crate::locale::t("Import").into()),
        });
        cx.spawn_in(window, async move |_, cx| {
            let Ok(Ok(Some(paths))) = picker.await else {
                return;
            };
            let _ = cx.update(|_, cx| {
                vault.update(cx, |vault, cx| {
                    vault.change(cx, |store| store.import(&paths));
                });
            });
        })
        .detach();
    }

    fn copy_vault_of(&mut self, id: u64, vault: &Entity<ProfileVault>, cx: &mut Context<Self>) {
        if self.profile_id == Some(id) {
            return;
        }
        let Some(name) = app::directory(cx)
            .get(id)
            .map(|profile| profile.name.clone())
        else {
            return;
        };
        let source = vaults::of(&app::profile_folder(id, cx), cx);
        vaults::copy_from(vault, &source, &name, cx);
    }

    /// The other profiles, with what their vaults hold.
    fn other_vaults(&self, cx: &mut Context<Self>) -> Vec<Other> {
        let profiles: Vec<_> = app::directory(cx)
            .profiles()
            .iter()
            .filter(|profile| Some(profile.id) != self.profile_id)
            .map(|profile| (profile.id, profile.name.clone()))
            .collect();
        profiles
            .into_iter()
            .map(|(id, name)| {
                let folder = app::profile_folder(id, cx);
                let mut other = Other {
                    id,
                    name,
                    notes: 0,
                    private_notes: 0,
                    files: 0,
                };
                // A profile that never kept anything is not given a vault only to count it.
                if folder.join("vault.json").exists() {
                    let vault = vaults::of(&folder, cx);
                    let book = vault.read(cx).store().book();
                    other.notes = book.note_count();
                    other.files = book.file_count();
                    other.private_notes = book
                        .entries()
                        .iter()
                        .filter(|entry| entry.is_private_note())
                        .count();
                }
                other
            })
            .collect()
    }

    fn tell_vault_pages(&self, detail: &Value) {
        let script = format!(
            "if (location.protocol === 'sid:' && location.hostname === 'settings') window.dispatchEvent(new CustomEvent('sid-vault', {{ detail: {detail} }}));"
        );
        for tab in self.tabs.iter().filter(|tab| shows_vault(&tab.address)) {
            self.engine.run_page_script(tab.id, &script);
        }
    }
}

fn shows_vault(address: &str) -> bool {
    ["sid://settings/memory", "sid://settings/vault"]
        .iter()
        .any(|page| {
            address
                .strip_prefix(page)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
        })
}

fn change(
    vault: &Entity<ProfileVault>,
    cx: &mut Context<BrowserWindow>,
    change: impl FnOnce(&mut Store),
) {
    vault.update(cx, |vault, cx| vault.change(cx, change));
}

fn vault_file(
    vault: &Entity<ProfileVault>,
    id: &str,
    cx: &mut Context<BrowserWindow>,
) -> Option<PathBuf> {
    let store = vault.read(cx).store();
    let entry = store.book().entry(id).filter(|entry| entry.is_file())?;
    Some(store.disk().path(&entry.path)).filter(|path| path.is_file())
}
