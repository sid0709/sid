use super::*;

impl BrowserWindow {
    /// Paints the highlights of the page that is open, once for each page and tab: called as
    /// often as the window polls, and quick when there is nothing to do.
    pub(in crate::window) fn sync_annotations(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() || self.full_agent {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.navigation.loading
            || self
                .annotations
                .handled
                .as_ref()
                .is_some_and(|(id, address)| *id == tab.id && *address == tab.address)
        {
            return;
        }
        let (id, address) = (tab.id, tab.address.clone());
        self.annotations.handled = Some((id, address.clone()));
        if !self.profile.annotations.has_page(&address) || !self.engine.has_page(id) {
            return;
        }
        self.paint_annotations(id, address, window, cx);
    }

    fn paint_annotations(
        &mut self,
        tab: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address,
        };
        cx.spawn_in(window, async move |view, cx| {
            // A page that cannot be read or painted stays as it is.
            let _ = paint(&page, &view, cx).await;
        })
        .detach();
    }

    /// Makes the page be looked at again: after a highlight is added, changed or taken away.
    pub(crate) fn repaint_annotations(&mut self) {
        self.annotations.handled = None;
    }

    /// Asks that the highlight with this id be scrolled to when its page shows.
    pub(crate) fn jump_to_annotation(&mut self, id: u64) {
        self.annotations.jump = Some(id);
        self.annotations.handled = None;
    }

    /// Highlights the text selected on the page that is open, in a colour, and with a note when
    /// asked to: a small editor opens on the page for it. `fallback` is the text the page menu
    /// saw selected, for when the page script cannot read the selection itself.
    pub(crate) fn highlight_selection(
        &mut self,
        color: HighlightColor,
        with_note: bool,
        fallback: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        let Some((tab, address, title)) = self
            .tabs
            .active()
            .map(|tab| (tab.id, tab.address.clone(), tab.title.clone()))
        else {
            return;
        };
        if annotation_key(&address).is_none() {
            return;
        }
        let page = PageInteraction {
            view: cx.entity().downgrade(),
            tab,
            address: address.clone(),
        };
        let labels = json!({
            "title": crate::locale::t("Note"),
            "save": crate::locale::t("Save"),
            "cancel": crate::locale::t("Cancel"),
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(world) = page.world(cx).await else {
                return;
            };
            let anchor = command(&page, world, "anchor", Value::Null, ANSWER, cx)
                .await
                .ok()
                .and_then(|reply| data(&reply).cloned());
            let text = |name: &str| {
                anchor
                    .as_ref()
                    .and_then(|anchor| anchor.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let (exact, prefix, suffix) = match &anchor {
                Some(_) => (text("exact"), text("prefix"), text("suffix")),
                // The page menu's own reading of the selection, with nothing around it.
                None => (fallback, String::new(), String::new()),
            };
            let added = view.update_in(cx, |browser, _, _| {
                let id = browser.profile.annotations.add(
                    &address,
                    &title,
                    (&exact, &prefix, &suffix),
                    color,
                    "",
                    now_seconds(),
                );
                if id.is_some() {
                    browser.save_profile();
                    browser.repaint_annotations();
                }
                id
            });
            let Ok(Some(id)) = added else {
                return;
            };
            if !with_note {
                return;
            }
            write_note(&page, &view, world, id, labels, cx).await;
        })
        .detach();
    }
}

/// Opens the note editor on the page and waits for it to be saved or cancelled, asking the
/// page how it is doing every half second, until the person leaves the page or ten minutes pass.
async fn write_note(
    page: &PageInteraction,
    view: &WeakEntity<BrowserWindow>,
    world: i64,
    id: u64,
    labels: Value,
    cx: &mut AsyncWindowContext,
) {
    let opened = command(
        page,
        world,
        "edit",
        json!({ "note": "", "labels": labels }),
        ANSWER,
        cx,
    )
    .await;
    if opened.is_err() {
        return;
    }
    let mut waited = Duration::ZERO;
    while waited < NOTE_TIME {
        Timer::after(Duration::from_millis(500)).await;
        waited += Duration::from_millis(500);
        let Ok(reply) = command(page, world, "poll", Value::Null, ANSWER, cx).await else {
            return;
        };
        let Some(state) = data(&reply) else {
            // The editor is gone without an answer: the page was reloaded.
            return;
        };
        match state["state"].as_str() {
            Some("saved") => {
                let note = state["note"].as_str().unwrap_or_default().to_owned();
                let _ = view.update_in(cx, |browser, _, _| {
                    if browser.profile.annotations.set_note(id, &note) {
                        browser.save_profile();
                        browser.repaint_annotations();
                    }
                });
                return;
            }
            Some("cancelled") => return,
            _ => {}
        }
    }
}
