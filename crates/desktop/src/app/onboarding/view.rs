use browser_core::Theme;
use gpui::{
    Context, Div, ExternalPaths, FontWeight, Render, SharedString, Stateful, Window, div,
    prelude::*, px, relative, rgb,
};

use crate::{
    appearance::system_is_light,
    icons::{icon, mark},
    lively::{DARK, LIGHT, Palette},
    locale::{phrase, t},
    profile_picker::import::sources::Source,
    window::drag,
};

use super::{Onboarding, Step};

const BLUE: u32 = 0x3259dc;

impl Render for Onboarding {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_light = system_is_light(window);
        let palette = if self.theme.is_light(system_light) {
            LIGHT
        } else {
            DARK
        };
        let stage_width =
            (window.viewport_size().width.to_f64() as f32 * 0.54 - 28.).clamp(290., 460.);
        div()
            .relative()
            .track_focus(&self.focus)
            .tab_group()
            .size_full()
            .bg(rgb(if palette.dark { 0x11131d } else { 0xf8f9fe }))
            .text_color(rgb(palette.ink))
            .font_family(".SystemUIFont")
            .line_height(px(20.))
            .on_action(
                cx.listener(|_, _: &crate::keymap::CloseWindow, window, _| window.remove_window()),
            )
            .on_action(
                cx.listener(|_, _: &crate::keymap::CloseTab, window, _| window.remove_window()),
            )
            .on_action(cx.listener(|view, _: &crate::keymap::Dismiss, window, cx| {
                view.back(window, cx);
            }))
            .on_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                match key.key.as_str() {
                    "tab"
                        if !key.modifiers.control
                            && !key.modifiers.platform
                            && !key.modifiers.alt =>
                    {
                        if key.modifiers.shift {
                            window.focus_prev();
                        } else {
                            window.focus_next();
                        }
                    }
                    "enter" if !key.modifiers.modified() && view.focus.is_focused(window) => {
                        view.next(window, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(drag::handle().absolute().inset_0().size_full())
            .child(
                div()
                    .size_full()
                    .flex()
                    .child(self.controls(palette, cx))
                    .child(
                        div()
                            .w(relative(0.54))
                            .flex_none()
                            .p(px(10.))
                            .pl_0()
                            .child(self.stage(palette, stage_width)),
                    ),
            )
    }
}

impl Onboarding {
    fn controls(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let (heading, detail) = match self.step {
            Step::Welcome => (
                t("A browser with room to think."),
                t("A place for your tabs, your work, and a little help from Sid when you need it."),
            ),
            Step::Appearance => (
                t("Make it yours."),
                t("Choose how Sid looks and where your tabs live."),
            ),
            Step::Bookmarks => (
                t("Bring your bookmarks."),
                t("Pick up where you left off with bookmarks from another browser."),
            ),
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .pt(px(if cfg!(target_os = "macos") { 52. } else { 28. }))
            .pb(px(32.))
            .px(px(32.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(mark(17.))
                            .child("Sid"),
                    )
                    .child(progress(self.step, palette)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(13.))
                    .child(
                        div()
                            .text_size(px(if self.step == Step::Welcome { 51. } else { 37. }))
                            .line_height(px(if self.step == Step::Welcome { 54. } else { 41. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(heading),
                    )
                    .child(
                        div()
                            .max_w(px(325.))
                            .text_size(px(15.))
                            .line_height(px(21.))
                            .text_color(rgb(palette.muted))
                            .child(detail),
                    )
                    .when(self.step == Step::Appearance, |body| {
                        body.child(self.preferences(palette, cx))
                    })
                    .when(self.step == Step::Bookmarks, |body| {
                        body.child(self.bookmark_options(palette, cx))
                    }),
            )
            .when(self.save_error, |panel| {
                panel.child(
                    div()
                        .pb(px(8.))
                        .text_size(px(13.))
                        .text_color(rgb(palette.amber))
                        .child(t("Sid couldn’t finish setup. Try again.")),
                )
            })
            .child(self.footer(palette, cx))
    }

    fn footer(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let welcome = self.step == Step::Welcome;
        let finish = self.step == Step::Bookmarks;
        let busy = finish && self.importing;
        let primary = if finish {
            t("Start browsing")
        } else if welcome {
            t("Get started")
        } else {
            t("Continue")
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                button(
                    "setup-secondary",
                    if welcome { t("Skip setup") } else { t("Back") },
                    palette,
                )
                .px(px(10.))
                .text_color(rgb(palette.muted))
                .hover(move |style| style.bg(rgb(palette.wash)))
                .on_click(cx.listener(move |view, _, window, cx| {
                    if welcome {
                        view.finish(true, window, cx);
                    } else {
                        view.back(window, cx);
                    }
                })),
            )
            .child(
                button("setup-primary", primary, palette)
                    .px(px(16.))
                    .bg(rgb(BLUE))
                    .border_color(rgb(BLUE))
                    .text_color(rgb(0xffffff))
                    .hover(|style| style.bg(rgb(0x2b4cba)))
                    .child(icon("forward", 14., 0xffffff))
                    .when(busy, |button| button.opacity(0.6).tab_stop(false))
                    .when(!busy, |button| {
                        button.on_click(cx.listener(|view, _, window, cx| view.next(window, cx)))
                    }),
            )
    }

    fn preferences(&self, palette: Palette, cx: &Context<Self>) -> Div {
        div()
            .mt(px(7.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                options(t("Theme")).child(
                    div().flex().gap(px(6.)).children(
                        [
                            (Theme::System, t("System")),
                            (Theme::Light, t("Light")),
                            (Theme::Dark, t("Dark")),
                        ]
                        .map(|(theme, label)| {
                            choice("setup-theme", label, self.theme == theme, palette)
                                .id(theme.key())
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.theme = theme;
                                    cx.notify();
                                }))
                        }),
                    ),
                ),
            )
            .child(
                options(t("Tab layout")).child(
                    div().flex().gap(px(6.)).children(
                        [
                            (false, t("Sidebar"), "setup-tabs-side"),
                            (true, t("Top bar"), "setup-tabs-top"),
                        ]
                        .map(|(horizontal, label, glyph)| {
                            choice(
                                "setup-tab-layout",
                                label,
                                self.horizontal_tabs == horizontal,
                                palette,
                            )
                            .id(("setup-tab-layout", usize::from(horizontal)))
                            .child(icon(glyph, 15., palette.muted))
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.horizontal_tabs = horizontal;
                                    cx.notify();
                                },
                            ))
                        }),
                    ),
                ),
            )
    }

    fn bookmark_options(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let label = if self.importing {
            t("Reading bookmarks…")
        } else if let Some(imported) = &self.imported {
            return div().mt(px(4.)).flex().flex_col().gap(px(8.)).child(
                div()
                    .p(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(palette.faded(palette.mint(), 0.4))
                    .text_size(px(13.))
                    .child(icon("check-circle-fill", 18., palette.mint()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(phrase("Ready to import from {}", &[&imported.name])),
                    )
                    .child(
                        button("remove-bookmarks", t("Remove import"), palette)
                            .px(px(7.))
                            .hover(move |style| style.bg(rgb(palette.wash)))
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.imported = None;
                                window.focus(&view.focus);
                                cx.notify();
                            })),
                    ),
            );
        } else {
            t("Choose a file or drop it here")
        };
        let disabled = self.importing;
        let mut panel = div().mt(px(4.)).flex().flex_col().gap(px(6.)).child(
            button("setup-bookmarks-file", label, palette)
                .h(px(62.))
                .w_full()
                .justify_center()
                .bg(palette.tint(0.05))
                .hover(move |style| style.bg(palette.tint(0.13)))
                .child(icon("import", 16., palette.accent_ink()))
                .when(disabled, |button| button.tab_stop(false).opacity(0.65))
                .when(!disabled, |button| {
                    button
                        .on_click(cx.listener(|view, _, window, cx| view.choose_file(window, cx)))
                        .on_drop(cx.listener(|view, files: &ExternalPaths, window, cx| {
                            if let [path] = files.paths() {
                                view.read_bookmarks(Source::from_file(path.clone()), window, cx);
                            } else {
                                view.import_error = Some(t("Drop one bookmarks file at a time."));
                                cx.notify();
                            }
                        }))
                }),
        );
        if let Some(sources) = &self.sources
            && !sources.is_empty()
        {
            panel = panel.child(
                button("setup-browser-sources", t("Import from a browser"), palette)
                    .px(px(8.))
                    .hover(move |style| style.bg(rgb(palette.wash)))
                    .child(icon(
                        if self.show_sources { "down" } else { "next" },
                        12.,
                        palette.muted,
                    ))
                    .when(disabled, |button| button.tab_stop(false).opacity(0.65))
                    .when(!disabled, |button| {
                        button.on_click(cx.listener(|view, _, _, cx| {
                            view.show_sources = !view.show_sources;
                            cx.notify();
                        }))
                    }),
            );
            if self.show_sources {
                panel = panel.child(
                    div()
                        .id("setup-source-list")
                        .max_h(px(83.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .children(sources.iter().enumerate().map(|(index, source)| {
                            let source = source.clone();
                            button("setup-browser-source", source.name.clone(), palette)
                                .id(("setup-browser-source", index))
                                .h(px(34.))
                                .hover(move |style| style.bg(rgb(palette.wash)))
                                .when(disabled, |row| row.opacity(0.65).tab_stop(false))
                                .when(!disabled, |row| {
                                    row.on_click(cx.listener(move |view, _, window, cx| {
                                        view.read_bookmarks(source.clone(), window, cx);
                                    }))
                                })
                        })),
                );
            }
        }
        panel.when_some(self.import_error, |panel, error| {
            panel.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(palette.amber))
                    .child(error),
            )
        })
    }
}

fn progress(step: Step, palette: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(palette.muted))
        .child(phrase("{} of 3", &[&(step.index() + 1)]))
        .children((0..3).map(|index| {
            div()
                .w(px(if index == step.index() { 16. } else { 5. }))
                .h(px(5.))
                .rounded_full()
                .bg(rgb(if index <= step.index() {
                    palette.accent_ink()
                } else {
                    palette.outline
                }))
        }))
}

fn options(label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

fn choice(
    id: &'static str,
    label: &'static str,
    selected: bool,
    palette: Palette,
) -> Stateful<Div> {
    button(id, label, palette)
        .flex_1()
        .min_w_0()
        .px(px(6.))
        .justify_center()
        .hover(move |style| style.bg(palette.tint(if selected { 0.18 } else { 0.07 })))
        .when(selected, |button| {
            button
                .bg(palette.tint(0.12))
                .border_color(rgb(palette.accent_ink()))
                .text_color(rgb(if palette.dark { 0xd4ddff } else { 0x2344ac }))
        })
        .child(icon("check", 12., palette.accent_ink()).opacity(if selected { 1. } else { 0. }))
}

fn button(id: &'static str, label: impl Into<SharedString>, palette: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .occlude()
        .cursor_pointer()
        .h(px(42.))
        .px(px(10.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(palette.control_line()))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .active(|style| style.opacity(0.80))
        .focus(move |style| {
            style
                .border_color(rgb(palette.accent_ink()))
                .shadow(palette.button_lift(palette.accent_ink(), 0.35))
        })
        .child(div().min_w_0().truncate().child(label.into()))
}
