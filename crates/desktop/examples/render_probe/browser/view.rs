use super::*;

impl Render for Browser {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.address.read(cx).text().to_string();
        if query != self.last_query {
            self.suppress_suggestions = false;
            self.suggestions_open = !query.is_empty();
            self.last_query = query.clone();
        }
        let matches = suggestions(&query);
        let show_suggestions =
            self.suggestions_open && !self.suppress_suggestions && !matches.is_empty();
        let tab = &self.tabs[self.active];
        let back_enabled = tab.can_go_back();
        let forward_enabled = tab.can_go_forward();
        let url = tab.url.clone();
        let reload_count = self.reload_count;
        let hud = format!(
            "{}  ·  frame {} µs  ·  copy {} µs  ·  {} frames",
            self.hud_size, self.hud_frame_us, self.hud_prep_us, self.hud_frames
        );
        let child_status = self.child_status.clone();
        let note = self.note.clone();
        let entity = cx.entity();

        div()
            .id("browser")
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x0e1014))
            .text_color(rgb(0xe8eaed))
            .text_size(px(13.))
            .track_focus(&self.focus)
            .key_context("Browser")
            .on_action(cx.listener(Self::go_back))
            .on_action(cx.listener(Self::go_forward))
            .on_action(cx.listener(Self::reload))
            .on_action(cx.listener(Self::focus_address))
            .on_action(cx.listener(Self::toggle_child))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::close_overlay))
            .child(self.tab_bar(cx))
            .child(self.toolbar(back_enabled, forward_enabled, cx))
            .child(
                div()
                    .flex_1()
                    .relative()
                    .min_h(px(0.))
                    .child(
                        div()
                            .size_full()
                            .bg(rgb(0x181a20))
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, _, window, app| {
                                        entity.update(app, |browser, cx| {
                                            browser.paint_page(bounds, window, cx);
                                        });
                                    },
                                )
                                .size_full(),
                            )
                            .on_scroll_wheel(cx.listener(Self::on_scroll))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                                    this.suggestions_open = false;
                                    window.focus(&this.focus);
                                    cx.notify();
                                }),
                            ),
                    )
                    .children(show_suggestions.then(|| suggestion_list(matches, cx))),
            )
            .child(status_bar(url, reload_count, hud, child_status, note))
    }
}

impl Browser {
    fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div()
            .flex()
            .flex_row()
            .items_end()
            .gap(px(4.))
            .px(px(8.))
            .pt(px(8.))
            .bg(rgb(0x171a21));
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = index == self.active;
            let title = tab.title.clone();
            row = row.child(
                div()
                    .px(px(12.))
                    .h(px(30.))
                    .items_center()
                    .rounded_tl(px(8.))
                    .rounded_tr(px(8.))
                    .bg(if active { rgb(0x0e1014) } else { rgb(0x242833) })
                    .text_color(if active { rgb(0xf5f7fb) } else { rgb(0xa8b0bd) })
                    .child(title)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.activate_tab(index, cx);
                        }),
                    ),
            );
        }
        row
    }

    fn toolbar(
        &self,
        back_enabled: bool,
        forward_enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(8.))
            .bg(rgb(0x0e1014))
            .child(nav_button(
                "←",
                back_enabled,
                cx.listener(Self::go_back_click),
            ))
            .child(nav_button(
                "→",
                forward_enabled,
                cx.listener(Self::go_forward_click),
            ))
            .child(nav_button("↻", true, cx.listener(Self::reload_click)))
            .child(self.address.clone())
            .child(nav_button(
                if self.show_child {
                    "Hide child"
                } else {
                    "Show child"
                },
                true,
                cx.listener(Self::toggle_click),
            ))
    }

    fn go_back_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.go_back(&GoBack, window, cx);
    }

    fn go_forward_click(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_forward(&GoForward, window, cx);
    }

    fn reload_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.reload(&Reload, window, cx);
    }

    fn toggle_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_child(&ToggleChild, window, cx);
    }
}

fn nav_button(
    label: &'static str,
    enabled: bool,
    on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let mut button = div()
        .h(px(32.))
        .px(px(10.))
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(0x3a4150))
        .bg(rgb(0x1c212b))
        .child(label);
    if enabled {
        button = button
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, on_click);
    } else {
        button = button.text_color(rgb(0x5d6572)).opacity(0.55);
    }
    button
}

fn suggestion_list(matches: Vec<&'static str>, cx: &mut Context<Browser>) -> impl IntoElement {
    let mut list = div()
        .absolute()
        .top(px(0.))
        .left(px(108.))
        .w(px(420.))
        .bg(rgb(0xf7f4ea))
        .text_color(rgb(0x1a1c16))
        .border_1()
        .border_color(rgb(0xc8c2b4))
        .rounded(px(10.))
        .shadow_lg()
        .py(px(4.))
        .occlude();
    for page in matches {
        let owned = page.to_string();
        list = list.child(
            div()
                .px(px(12.))
                .h(px(32.))
                .items_center()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(0xe7e0d0)))
                .child(page.to_string())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.navigate_to(owned.clone(), cx);
                    }),
                ),
        );
    }
    deferred(list).with_priority(1)
}

fn status_bar(
    url: String,
    reload_count: u64,
    hud: String,
    child_status: SharedString,
    note: SharedString,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(10.))
        .py(px(6.))
        .bg(rgb(0x171a21))
        .text_size(px(11.))
        .text_color(rgb(0xb7c0cc))
        .child(format!("{url}   ·   reloads {reload_count}   ·   {hud}"))
        .child(child_status)
        .child(note)
}
