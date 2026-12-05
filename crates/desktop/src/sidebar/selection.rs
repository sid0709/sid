use browser_core::translation_language;
use gpui::{AppContext as _, ClipboardItem, Context, Window};

use super::{BrowserWindow, Entry, agent};
use crate::agent_settings::AgentHub;

impl BrowserWindow {
    pub(crate) fn show_lasso_code(
        &mut self,
        title: String,
        code: String,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_about_page(window, cx);
        if copy {
            cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
        }
        self.sidebar.history_open = false;
        self.sidebar.append(Entry::User(title));
        self.sidebar.append(Entry::Reply(code));
        cx.notify();
    }

    /// Asks about words picked on the page, or with `area` about a part of it drawn round.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ask_lasso_selection(
        &mut self,
        title: String,
        prompt: String,
        area: bool,
        text: String,
        image: Option<String>,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_about_page(window, cx);
        if self.sidebar.has_run() || self.full_run.is_some() {
            self.sidebar.append(Entry::Activity(
                "Finish or stop the active run before using a shortcut.".into(),
            ));
            cx.notify();
            return;
        }
        self.sidebar.history_open = false;
        self.sidebar.append(Entry::User(title));
        self.sidebar
            .append(Entry::Activity("Reading your selection".into()));
        let hub = cx.global::<AgentHub>().clone();
        let chat = self.sidebar.chat.clone();
        let preferences = &self.profile.preferences;
        let answer_language = translation_language(&preferences.agent.answer_language);
        let prompt = prompt.replace(
            "{language}",
            answer_language
                .or_else(|| translation_language(&preferences.web.translation_target))
                .map_or("English", |(_, name)| name),
        );
        let language = answer_language.map(|(_, name)| name).unwrap_or_default();
        let (url, page_title) = self.tabs.active().map_or_else(Default::default, |tab| {
            (tab.address.clone(), tab.title.clone())
        });
        let cited: Vec<(String, String)> = browser_core::web_address(&url)
            .map(|_| {
                let label = if page_title.trim().is_empty() {
                    url.clone()
                } else {
                    page_title.clone()
                };
                vec![(label, url.clone())]
            })
            .unwrap_or_default();
        let picked = agent::Picked {
            area,
            text,
            image,
            url,
            title: page_title,
        };
        let work = cx.background_spawn(async move {
            agent::ask_picked(&hub, &chat, &picked, &prompt, language)
        });
        self.sidebar.selection = Some(cx.spawn_in(window, async move |view, cx| {
            let result = work.await;
            let _ = view.update_in(cx, |browser, _, cx| {
                browser.sidebar.selection.take();
                match result {
                    Ok(reply) => {
                        if copy {
                            let value = first_code_block(&reply).unwrap_or_else(|| reply.clone());
                            cx.write_to_clipboard(ClipboardItem::new_string(value));
                        }
                        browser.sidebar.append(Entry::Reply(reply));
                        if !cited.is_empty() {
                            browser.sidebar.append(Entry::Sources(cited));
                        }
                    }
                    Err(error) => browser.sidebar.append(Entry::Reply(error)),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

fn first_code_block(answer: &str) -> Option<String> {
    let mut lines = answer.lines();
    lines.find(|line| line.trim_start().starts_with("```"))?;
    let mut code = Vec::new();
    for line in lines {
        if line.trim_start().starts_with("```") {
            return Some(code.join("\n"));
        }
        code.push(line);
    }
    None
}
