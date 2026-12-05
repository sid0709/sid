use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{app, icons::icon, lively::Palette};

use super::{PickerMode, ProfilePicker, action, error_message};

impl ProfilePicker {
    pub(in crate::profile_picker) fn import_view(
        &self,
        id: u64,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let name = app::directory(cx)
            .get(id)
            .map_or("this profile", |profile| profile.name.as_str());
        div().flex_1().min_h_0().child(
            div()
                .id("import-profiles-scroll")
                .h_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .mx_auto()
                        .w_full()
                        .max_w(px(580.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .p(px(28.))
                        .child(
                            div()
                                .text_size(px(26.))
                                .line_height(px(32.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Import browser data"),
                        )
                        .child(
                            div()
                                .text_color(rgb(palette.muted))
                                .child(format!("Import into {name}.")),
                        )
                        .child(self.import_choices(palette, cx))
                        .child(self.source_rows(palette, cx))
                        .when(self.imports.busy, |view| view.child("Importing…"))
                        .when_some(self.imports.report.clone(), |view, report| {
                            view.child(report)
                        })
                        .when_some(self.error.clone(), |view, error| {
                            view.child(error_message(error, palette))
                        })
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .gap(px(8.))
                                .child(action("back-from-import", "Back", palette, false).on_click(
                                    cx.listener(|picker, _, window, cx| {
                                        picker.show(PickerMode::List, window, cx)
                                    }),
                                ))
                                .child(
                                    action(
                                        "browse-import",
                                        "Choose bookmarks file…",
                                        palette,
                                        true,
                                    )
                                    .when(self.imports.busy, |button| button.opacity(0.45))
                                    .when(
                                        !self.imports.busy,
                                        |button| {
                                            button.on_click(cx.listener(|picker, _, window, cx| {
                                                picker.select_import_file(window, cx)
                                            }))
                                        },
                                    ),
                                ),
                        ),
                ),
        )
    }

    fn import_choices(&self, palette: Palette, cx: &Context<Self>) -> Div {
        div().flex().gap(px(8.)).children(
            [
                (
                    "import-bookmarks",
                    "Bookmarks",
                    self.imports.choices.bookmarks,
                ),
                ("import-history", "History", self.imports.choices.history),
            ]
            .map(|(id, label, enabled)| {
                action(id, label, palette, enabled)
                    .child(icon(
                        if enabled { "check" } else { "plus" },
                        14.,
                        palette.muted,
                    ))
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

    fn source_rows(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let container = div().flex().flex_col().gap(px(4.));
        let Some(sources) = &self.imports.sources else {
            return container.child("Looking for browser profiles…");
        };
        if sources.is_empty() {
            return container
                .child("No readable Chrome, Edge, Safari or Firefox profiles were found.");
        }
        container.children(sources.iter().enumerate().map(|(index, source)| {
            let bookmarks = self.imports.choices.bookmarks && source.bookmarks.is_some();
            let history = self.imports.choices.history && source.history.is_some();
            let enabled = !self.imports.busy && (bookmarks || history);
            let source = source.clone();
            action("import-source", source.name.clone(), palette, false)
                .id(("import-source", index))
                .when(!enabled, |row| row.opacity(0.45))
                .when(enabled, |row| {
                    row.on_click(cx.listener(move |picker, _, window, cx| {
                        picker.import_source(source.clone(), bookmarks, history, window, cx);
                    }))
                })
        }))
    }
}
