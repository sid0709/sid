use super::*;

impl BrowserWindow {
    /// The line that sends the text to the agent. A private window, or a profile with AI
    /// turned off, has no agent.
    pub(super) fn ask_suggestion(&self) -> Option<Suggestion> {
        let (scope, text) = scope(&self.suggestions.query);
        (scope.is_none() && !text.is_empty() && self.uses_ai())
            .then(|| Suggestion::Ask(text.to_owned()))
    }

    /// Forgets the list, and the answer of the search engine that may still be coming.
    pub(in crate::window) fn forget_suggestions(&mut self) {
        self.suggestions = Suggestions::default();
    }

    /// Forgets the list, and closes the command bar that shows it.
    pub(in crate::window) fn clear_suggestions(&mut self, cx: &mut Context<Self>) {
        self.forget_suggestions();
        if self.popup == Some(Popup::CommandBar) {
            self.dismiss_popup();
            cx.notify();
        }
    }

    /// The rows of the command bar, the one the highlight is on, and whether they are the ones
    /// of an address nobody has changed.
    pub(crate) fn suggestion_items(&self) -> (&[Suggestion], Option<usize>, bool) {
        (
            &self.suggestions.values,
            self.suggestions.selected,
            self.suggestions.idle,
        )
    }

    /// Moves the highlight one row on, or back, round the ends of the list.
    pub(in crate::window) fn select_suggestion(&mut self, forward: bool, cx: &mut Context<Self>) {
        let length = self.suggestions.values.len();
        if length == 0 || self.popup != Some(Popup::CommandBar) {
            return;
        }
        let row = self
            .suggestions
            .selected
            .map_or(if forward { 0 } else { length - 1 }, |index| {
                if forward {
                    (index + 1) % length
                } else {
                    (index + length - 1) % length
                }
            });
        self.suggestions.selected = Some(row);
        self.suggestions.moved = true;
        self.command_scroll.scroll_to_item(items::child_index(
            &self.suggestions.values,
            self.suggestions.idle,
            row,
        ));
        cx.notify();
    }

    /// Puts the highlight on the row the pointer is on.
    pub(crate) fn hover_suggestion(&mut self, index: usize, cx: &mut Context<Self>) {
        self.suggestions.moved = true;
        if self.suggestions.selected != Some(index) && index < self.suggestions.values.len() {
            self.suggestions.selected = Some(index);
            cx.notify();
        }
    }

    /// What Return does in the command bar. The page's own address, which nobody has changed or
    /// moved off, loads again, as Return in any address bar does; else the row the highlight is
    /// on is opened. False where there is neither, and the text typed is taken to its address.
    pub(in crate::window) fn command_enter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let text = self.address.read(cx).text().trim().to_owned();
        if !text.is_empty() && text == visible_address(&self.tabs) && !self.suggestions.moved {
            self.clear_suggestions(cx);
            self.leave_address(window, cx);
            self.reload(false);
            return true;
        }
        let Some(index) = self.suggestions.selected else {
            return false;
        };
        self.open_suggestion(index, window, cx);
        true
    }

    pub(crate) fn open_suggestion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.suggestions.values.get(index).cloned() else {
            return;
        };
        self.clear_suggestions(cx);
        match item {
            Suggestion::Search(text) => {
                let address = search_address(self.profile.search_engine.endpoint(), &text);
                self.open_from_address(address, window, cx);
            }
            Suggestion::Go { text, new_tab } => {
                let address = self.address_for(&text);
                let apart = std::mem::take(&mut self.address_new_tab) || new_tab;
                self.open_url(address, apart, window, cx);
            }
            Suggestion::Bookmark(link) | Suggestion::History(link) => {
                self.open_from_address(link.url, window, cx);
            }
            Suggestion::Tab { id, .. } => {
                self.leave_address(window, cx);
                self.activate_search_result(id, window, cx);
            }
            Suggestion::Answer { answer, .. } => {
                cx.write_to_clipboard(ClipboardItem::new_string(answer));
                self.leave_address(window, cx);
            }
            Suggestion::Command(command) => {
                self.leave_address(window, cx);
                (address_actions::COMMANDS[command].run)(self, window, cx);
            }
            Suggestion::Do(action) => {
                self.leave_address(window, cx);
                action.run(self, window, cx);
            }
            Suggestion::Ask(text) => self.ask_from_address(text, window, cx),
        }
    }

    fn open_from_address(&mut self, address: String, window: &mut Window, cx: &mut Context<Self>) {
        let new_tab = std::mem::take(&mut self.address_new_tab);
        self.open_url(address, new_tab, window, cx);
    }

    /// Puts the address bar back to the current page and gives the focus back to the page.
    fn leave_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.address_new_tab = false;
        self.sync_address(cx);
        self.focus_page(window);
    }

    /// Sends what was typed in the address bar to the agent as its request.
    pub(crate) fn ask_from_address(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() || text.trim().is_empty() {
            return;
        }
        self.clear_suggestions(cx);
        self.leave_address(window, cx);
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(text, cx));
        self.submit_agent(window, cx);
    }

    /// The start page's Ask button: what was typed in its box goes to the agent and the box is
    /// emptied; with nothing typed, the agent panel opens.
    pub(crate) fn ask_from_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind.is_private() {
            return;
        }
        let text = self.home_search.read(cx).text().trim().to_owned();
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
        if text.is_empty() {
            return;
        }
        self.home_search
            .update(cx, |input, cx| input.set_text("", cx));
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(text, cx));
        self.submit_agent(window, cx);
    }

    /// The Ask button: a question typed in the address bar goes to the agent, otherwise the
    /// agent panel opens as before.
    pub(crate) fn ask_from_toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = {
            let input = self.address.read(cx);
            input
                .focus_handle(cx)
                .is_focused(window)
                .then(|| input.typed().trim().to_owned())
        };
        match typed {
            Some(text) if !text.is_empty() && scope(&text).0.is_none() => {
                self.ask_from_address(text, window, cx);
            }
            _ => self.toggle_agent(window, cx),
        }
    }
}
