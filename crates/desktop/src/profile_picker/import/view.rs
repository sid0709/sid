//! Importing, as the canvas draws it: Profiles to go back, "Import browser data", the profile to
//! import into, the browsers found on this Mac to import from, what to bring (bookmarks, history),
//! and Choose a bookmarks file… or Import.

use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px};

use super::super::{
    look::{Look, ring},
    parts::{Kind, ON_CHIP, button, checkbox, colour_index, label, mark},
};
use super::{PickerMode, ProfilePicker, error_message, sources::Source};
use crate::{app, chrome::plain, icons::icon};

impl ProfilePicker {
    pub(in crate::profile_picker) fn import_view(
        &self,
        id: u64,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let chosen = self.chosen_source();
        let ready = !self.imports.busy && chosen.is_some();
        let run = match chosen {
            Some((_, source)) => format!("Import from {}", source.name),
            None => "Import".to_owned(),
        };
        div().flex_1().min_h_0().child(
            div()
                .id("import-profiles-scroll")
                .h_full()
                .overflow_y_scroll()
                .child(
                    div().pt(px(16.)).px(px(48.)).pb(px(24.)).flex().justify_center().child(
                        div()
                            .w(px(560.))
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .child(div().flex().child(back(look, cx)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(28.))
                                            .line_height(px(34.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Import browser data"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .line_height(px(22.))
                                            .text_color(look.tk.ink_secondary)
                                            .child("Bring in bookmarks and history from another browser on this Mac."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(label("Import into"))
                                    .child(self.targets(id, look, cx)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(label("From"))
                                    .child(self.source_list(look, cx)),
                            )
                            .child(self.import_choices(look, cx))
                            .when(self.imports.busy, |view| view.child("Importing…"))
                            .when_some(self.imports.report.clone(), |view, report| {
                                view.child(done(report, look))
                            })
                            .when_some(self.error.clone(), |view, error| {
                                view.child(error_message(error, look))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        button(
                                            "browse-import",
                                            None,
                                            "Choose a bookmarks file…",
                                            Kind::Link,
                                            38.,
                                            !self.imports.busy,
                                            look,
                                        )
                                        .when(self.imports.busy, |button| button.opacity(0.45))
                                        .when(!self.imports.busy, |button| {
                                            button.on_click(cx.listener(|picker, _, window, cx| {
                                                picker.select_import_file(window, cx)
                                            }))
                                        }),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        button("run-import", None, run, Kind::Primary, 40., ready, look)
                                            .when(ready, |button| {
                                                button.on_click(cx.listener(|picker, _, window, cx| {
                                                    if let Some((_, source)) = picker.chosen_source() {
                                                        let (bookmarks, history) = picker.brings(source);
                                                        let source = source.clone();
                                                        picker.import_source(source, bookmarks, history, window, cx);
                                                    }
                                                }))
                                            }),
                                    ),
                            ),
                    ),
                ),
        )
    }

    /// The source chosen in the list, while it has something of what is asked for.
    fn chosen_source(&self) -> Option<(usize, &Source)> {
        let index = self.imports.selected?;
        let source = self.imports.sources.as_ref()?.get(index)?;
        let (bookmarks, history) = self.brings(source);
        (bookmarks || history).then_some((index, source))
    }

    /// What importing `source` brings: bookmarks and history, as asked for and as it has them.
    fn brings(&self, source: &Source) -> (bool, bool) {
        (
            self.imports.choices.bookmarks && source.bookmarks.is_some(),
            self.imports.choices.history && source.history.is_some(),
        )
    }

    /// The profiles to import into, the chosen one ringed in the blue.
    fn targets(&self, chosen: u64, look: Look, cx: &Context<Self>) -> Div {
        let profiles = app::directory(cx);
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(profiles.profiles().iter().map(|profile| {
                let id = profile.id;
                let on = id == chosen;
                div()
                    .id(("import-target", id))
                    .h(px(40.))
                    .pl(px(6.))
                    .pr(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(design_tokens::radius::button(40.))
                    .bg(look.card)
                    .shadow(vec![if on {
                        ring(look.accent, 2.)
                    } else {
                        ring(look.ring, 1.)
                    }])
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .child(mark(
                        look,
                        ON_CHIP,
                        Some(id),
                        colour_index(id, cx),
                        &profile.name,
                        cx,
                    ))
                    .child(profile.name.clone())
                    .on_click(cx.listener(move |picker, _, _, cx| {
                        picker.mode = PickerMode::Import(id);
                        picker.imports.report = None;
                        cx.notify();
                    }))
            }))
    }

    /// The browsers found on this Mac, one to choose; one with nothing of what is asked for is faint.
    fn source_list(&self, look: Look, cx: &Context<Self>) -> Div {
        let card = div()
            .flex()
            .flex_col()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(vec![ring(look.ring, 1.)]);
        let Some(sources) = &self.imports.sources else {
            return card.child(note("Looking for browser profiles…", look));
        };
        if sources.is_empty() {
            return card.child(note(
                "No readable Chrome, Edge, Safari or Firefox profiles were found.",
                look,
            ));
        }
        let count = sources.len();
        card.children(sources.iter().enumerate().map(|(index, source)| {
            let (bookmarks, history) = self.brings(source);
            let usable = bookmarks || history;
            let on = usable && self.imports.selected == Some(index);
            let wash = look.grey;
            let detail = match (source.bookmarks.is_some(), source.history.is_some()) {
                (true, true) => "Bookmarks and history",
                (true, false) => "Bookmarks",
                (false, true) => "History",
                (false, false) => "Nothing to import",
            };
            div()
                .id(("import-source", index))
                .min_h(px(52.))
                .py(px(7.))
                .px(px(16.))
                .flex()
                .items_center()
                .gap(px(14.))
                .when(index == 0, |row| row.rounded_t(px(16.)))
                .when(index + 1 == count, |row| row.rounded_b(px(16.)))
                .when(index > 0, |row| row.border_t_1().border_color(look.line))
                .when(!usable, |row| row.opacity(0.45))
                .when(usable, |row| {
                    row.cursor_pointer()
                        .hover(move |style| style.bg(wash))
                        .on_click(cx.listener(move |picker, _, _, cx| {
                            picker.imports.selected = Some(index);
                            cx.notify();
                        }))
                })
                .child(radio(on, look))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(source.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.tk.ink_secondary)
                                .child(detail),
                        ),
                )
        }))
    }

    /// Bookmarks and History, each a checkbox.
    fn import_choices(&self, look: Look, cx: &Context<Self>) -> Div {
        div().flex().items_center().gap(px(22.)).children(
            [
                (
                    "import-bookmarks",
                    "Bookmarks",
                    self.imports.choices.bookmarks,
                ),
                ("import-history", "History", self.imports.choices.history),
            ]
            .map(|(id, title, on)| {
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .child(checkbox(on, look))
                    .child(title)
                    .on_click(cx.listener(move |picker, _, _, cx| {
                        let flag = if id == "import-bookmarks" {
                            &mut picker.imports.choices.bookmarks
                        } else {
                            &mut picker.imports.choices.history
                        };
                        *flag = !*flag;
                        cx.notify();
                    }))
            }),
        )
    }
}

/// Profiles, back to the picker.
fn back(look: Look, cx: &Context<ProfilePicker>) -> impl IntoElement {
    let wash = look.grey;
    div()
        .id("back-from-import")
        .h(px(34.))
        .ml(px(-10.))
        .pl(px(8.))
        .pr(px(12.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .rounded(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |style| style.bg(wash))
        .child(icon("back", 16., plain(look.tk.ink)))
        .child("Profiles")
        .on_click(cx.listener(|picker, _, window, cx| picker.show(PickerMode::List, window, cx)))
}

/// A round mark of choice: a thick blue rim when chosen, a thin grey one otherwise.
fn radio(on: bool, look: Look) -> Div {
    let dot = div().flex_none().size(px(18.)).rounded_full();
    if on {
        dot.border(px(5.)).border_color(look.accent)
    } else {
        dot.border(px(1.5)).border_color(look.add_rim)
    }
}

/// A line inside the list of sources while there are none to show.
fn note(text: &'static str, look: Look) -> Div {
    div()
        .px(px(16.))
        .py(px(16.))
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(look.tk.ink_secondary)
        .child(text)
}

/// What an import brought, in the green of what went well.
fn done(report: SharedString, look: Look) -> Div {
    div()
        .py(px(12.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(look.open_ink)
        .bg(look.open_wash)
        .child(icon("check", 16., plain(look.open_ink)))
        .child(report)
}
