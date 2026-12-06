use std::{fs::File, io::Read as _, path::Path};

use gpui::{AppContext as _, Context, PathPromptOptions, PromptLevel, Window};
use sid_harness::skill::{Skill, built_in};

use crate::{
    private_data::{Change, Record, Summary},
    window::BrowserWindow,
};

enum Imported {
    Skill { skill: Skill, source: String },
    Notes(Vec<Summary>),
}

impl BrowserWindow {
    pub(super) fn import_agent_file(
        &self,
        skill: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.private_store() else {
            return;
        };
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if skill {
                    "Import a skill"
                } else {
                    "Import a vault note"
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(Ok(Some(mut paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.pop() else {
                return;
            };
            let result = cx
                .background_spawn(async move {
                    let text = read(&path)?;
                    if skill {
                        let skill =
                            Skill::parse(&text).map_err(|_| "The file is not a valid SKILL.md.")?;
                        if built_in(&skill.name).is_some() {
                            return Err("Use a name different from the built-in skills.".into());
                        }
                        return Ok(Imported::Skill {
                            skill,
                            source: text,
                        });
                    }
                    let title = path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .filter(|name| !name.is_empty())
                        .ok_or("Use a file with a text name.")?
                        .chars()
                        .take(100)
                        .collect();
                    let record = Record::Note(browser_core::AgentNote { title, text });
                    store
                        .update(Change::Save { id: None, record })
                        .map(Imported::Notes)
                })
                .await;
            let _ = view.update_in(cx, |browser, _, cx| {
                match result {
                    Ok(Imported::Notes(rows)) => {
                        browser.internal_pages.update_private_rows(rows);
                        browser
                            .internal_pages
                            .status("File imported into the Memory Vault.", false);
                    }
                    Ok(Imported::Skill { skill, source }) => {
                        let skills = &mut browser.profile.preferences.agent.custom_skills;
                        if skills.len() < 50 || skills.contains_key(&skill.name) {
                            skills.insert(skill.name, source);
                            browser.save_profile();
                            browser.publish_internal_pages(cx);
                            browser.internal_pages.status(
                                "Skill imported. Enable it to use it on the next run.",
                                false,
                            );
                        } else {
                            browser
                                .internal_pages
                                .status("Remove a skill before adding another.", true);
                        }
                    }
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    pub(super) fn view_saved_note(&self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.private_store() else {
            return;
        };
        let read = cx.background_spawn(async move { store.entry(&id) });
        cx.spawn_in(window, async move |view, cx| {
            let result = read.await;
            let _ = view.update_in(cx, |_, window, cx| match result {
                Ok(Some(Record::Note(note))) => {
                    let preview: String = note.text.chars().take(6000).collect();
                    drop(window.prompt(
                        PromptLevel::Info,
                        &note.title,
                        Some(&preview),
                        &[crate::locale::t("Close")],
                        cx,
                    ));
                }
                _ => drop(window.prompt(
                    PromptLevel::Info,
                    crate::locale::t("Could not open the note"),
                    None,
                    &[crate::locale::t("OK")],
                    cx,
                )),
            });
        })
        .detach();
    }
}

fn read(path: &Path) -> Result<String, String> {
    const MAX: u64 = 40_000;
    let file = File::open(path).map_err(|_| "Could not open the selected file.")?;
    let mut text = String::new();
    file.take(MAX + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Choose a UTF-8 text file.")?;
    if text.len() as u64 > MAX || text.trim().is_empty() || text.contains('\0') {
        return Err("Choose a nonempty text file under 40 KB.".into());
    }
    Ok(text)
}
