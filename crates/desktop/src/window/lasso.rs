mod picture;
mod selection;
mod watch;

use std::time::Duration;

use browser_core::{LassoMode, site_origin};
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{Context, PromptLevel, Window};

use super::{BrowserWindow, page_interaction::PageInteraction};
use crate::chrome::popup::Popup;

pub(super) use selection::{Clip, Selection};
pub(super) use watch::LiveWatch;

impl BrowserWindow {
    pub(super) fn select_for_agent(
        &mut self,
        area: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.uses_ai() {
            return;
        }
        let prefs = &self.profile.preferences.lasso;
        if !(if area { prefs.area } else { prefs.selection }) {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(origin) = site_origin(&tab.address) else {
            return;
        };
        let tab_id = tab.id;
        let address = tab.address.clone();
        if self
            .lasso_selecting
            .as_ref()
            .is_some_and(|(id, url)| *id == tab_id && *url == address)
        {
            return;
        }
        self.close_popup(window, cx);
        self.lasso_selecting = Some((tab_id, address.clone()));
        cx.spawn_in(window, async move |view, cx| {
            let page = PageInteraction {
                view,
                tab: tab_id,
                address,
            };
            let result = async {
                let world = page.world(cx).await?;
                page.request(
                    PageRequest::Interact(Request::Select {
                        world,
                        origin,
                        area,
                    }),
                    Duration::from_secs(34),
                    cx,
                )
                .await
            }
            .await;
            let _ = page.view.update_in(cx, |browser, window, cx| {
                if browser
                    .lasso_selecting
                    .as_ref()
                    .is_none_or(|(id, url)| *id != page.tab || *url != page.address)
                {
                    return;
                }
                browser.lasso_selecting = None;
                if !page.is_current(browser) {
                    return;
                }
                match result {
                    Ok(response) => {
                        let value = &response["result"]["value"];
                        let picked = if area {
                            Selection::area(value)
                        } else {
                            value.as_str().map(Selection::text)
                        };
                        if let Some(picked) =
                            picked.filter(|picked| picked.clip.is_some() || !picked.text.is_empty())
                        {
                            browser.show_lasso_actions(picked, window, cx);
                        } else if !area {
                            drop(window.prompt(
                                PromptLevel::Info,
                                crate::locale::t("Select some text first"),
                                None,
                                &[crate::locale::t("OK")],
                                cx,
                            ));
                        }
                    }
                    Err(error) => drop(window.prompt(
                        PromptLevel::Info,
                        crate::locale::t("Could not read the selection"),
                        Some(&error),
                        &[crate::locale::t("OK")],
                        cx,
                    )),
                }
            });
        })
        .detach();
    }

    pub(crate) fn compose_selection(
        &mut self,
        area: bool,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut selection = Selection::text(text);
        if area {
            selection.mode = LassoMode::Area;
        }
        self.show_lasso_actions(selection, window, cx);
    }

    fn show_lasso_actions(
        &mut self,
        selection: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.uses_ai() {
            return;
        }
        self.dismiss_popup();
        let Some(tab) = self.tabs.active() else {
            return;
        };
        self.lasso_selection = Some((tab.id, tab.address.clone(), selection));
        self.toggle_popup(Popup::LassoActions, window, cx);
    }

    pub(crate) fn lasso_actions(&self) -> impl Iterator<Item = (u32, &str)> {
        self.profile
            .preferences
            .lasso
            .shortcuts
            .iter()
            .filter(|item| {
                self.lasso_selection
                    .as_ref()
                    .is_some_and(|(_, _, pick)| pick.mode == item.mode)
            })
            .map(|item| (item.id, item.name.as_str()))
    }

    pub(crate) fn run_lasso_action(
        &mut self,
        id: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((source, address, selection)) = self.lasso_selection.take() else {
            return;
        };
        if !self
            .tabs
            .active()
            .is_some_and(|tab| tab.id == source && tab.address == address)
        {
            self.close_popup(window, cx);
            return;
        }
        let prefs = &self.profile.preferences.lasso;
        let Some(id) = id else {
            let prompt = match selection.mode {
                LassoMode::Text => prefs.selection_prompt.as_str(),
                LassoMode::Area => prefs.area_prompt.as_str(),
            };
            let draft = format!("{prompt}\n\nSelected text\n{}", selection.text);
            if selection.clip.is_some() {
                self.ask_lasso_picture(
                    selection,
                    "Selected area".into(),
                    prompt.into(),
                    false,
                    window,
                    cx,
                );
            } else {
                self.ask_about_page(window, cx);
                self.sidebar
                    .input
                    .update(cx, |input, cx| input.set_text(draft, cx));
            }
            return;
        };
        let Some(shortcut) = prefs
            .shortcuts
            .iter()
            .find(|item| item.id == id && item.mode == selection.mode)
        else {
            return;
        };
        let name = shortcut.name.clone();
        let prompt = shortcut.prompt.clone();
        let copy = shortcut.copy_answer;
        if shortcut.prefer_page_code && !selection.code.trim().is_empty() {
            self.show_lasso_code(name, selection.code, copy, window, cx);
        } else if selection.clip.is_some() {
            self.ask_lasso_picture(selection, name, prompt, copy, window, cx);
        } else {
            self.ask_lasso_selection(name, prompt, false, selection.text, None, copy, window, cx);
        }
    }
}
