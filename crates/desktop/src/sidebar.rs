mod components;
mod composer;
mod done;
mod empty;
mod header;
mod history;
mod notices;
mod running;

use gpui::{App, ClickEvent, Context, Div, Window, div, prelude::*, px, rgb};

use crate::{
    icons::icon,
    lively::{ACCENT, DARK, LIGHT, Palette},
    window::BrowserWindow,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Done,
    Empty,
    Running,
    Asking,
    Problems,
    Dark,
}

impl Scene {
    const PREVIEWS: [(Self, &'static str); 6] = [
        (Self::Empty, "Empty"),
        (Self::Running, "A run going"),
        (Self::Done, "Done"),
        (Self::Asking, "Asking the person"),
        (Self::Problems, "Problems and limits"),
        (Self::Dark, "Done, in dark"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlay {
    History,
    Preview,
    PageOptions,
    Model,
    Mode,
}

#[derive(Clone, Copy)]
enum Action {
    Hide,
    Scene(Scene),
    Overlay(Overlay),
    Steps,
    Sources,
}

pub(crate) struct Sidebar {
    pub open: bool,
    scene: Scene,
    overlay: Option<Overlay>,
    steps: bool,
    sources: bool,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            open: true,
            scene: Scene::Done,
            overlay: None,
            steps: false,
            sources: false,
        }
    }
}

impl Sidebar {
    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.overlay = None;
    }

    pub(crate) fn width(&self, window_width: f32) -> f32 {
        if self.open {
            (window_width - 320.).clamp(296., 396.)
        } else {
            0.
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Hide => self.toggle(),
            Action::Scene(scene) => {
                self.scene = scene;
                self.overlay = None;
                self.steps = false;
                self.sources = false;
            }
            Action::Overlay(overlay) => {
                self.overlay = (self.overlay != Some(overlay)).then_some(overlay);
            }
            Action::Steps => self.steps = !self.steps,
            Action::Sources => self.sources = !self.sources,
        }
    }

    fn palette(&self) -> Palette {
        if self.scene == Scene::Dark {
            DARK
        } else {
            LIGHT
        }
    }

    pub(crate) fn render(&self, width: f32, height: f32, cx: &Context<BrowserWindow>) -> Div {
        if !self.open {
            return div();
        }
        let palette = self.palette();
        let content = match self.scene {
            Scene::Done | Scene::Dark => done::render(self, palette, cx),
            Scene::Empty => empty::render(palette, height),
            Scene::Running => running::render(palette),
            Scene::Asking => notices::asking(palette, cx),
            Scene::Problems => notices::problems(palette, cx),
        };
        let mut panel = palette
            .card()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .text_color(rgb(palette.ink))
            .shadow(palette.panel_lift())
            .child(self.header(palette, cx))
            .child(
                div()
                    .id("sid-flow")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(16.))
                    .pt(px(6.))
                    .pb(px(10.))
                    .child(content),
            )
            .child(composer::render(self.scene, palette, width < 364., cx));
        let popup = match self.overlay {
            Some(Overlay::History) => Some(history::render(palette, cx)),
            Some(Overlay::Preview) => Some(self.preview_menu(palette, cx)),
            Some(Overlay::PageOptions | Overlay::Model | Overlay::Mode) => {
                self.overlay.map(|menu| composer::menu(menu, palette))
            }
            None => None,
        };
        if let Some(popup) = popup {
            panel = panel.child(popup);
        }
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .p(px(8.))
            .child(panel)
    }

    fn preview_menu(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        components::popover(palette)
            .absolute()
            .top(px(50.))
            .right(px(12.))
            .w(px(190.))
            .p(px(5.))
            .children(
                Scene::PREVIEWS
                    .iter()
                    .enumerate()
                    .map(|(index, &(scene, label))| {
                        div()
                            .id(("sidebar-preview", index))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(32.))
                            .px(px(9.))
                            .rounded(px(8.))
                            .text_size(px(13.))
                            .hover(|s| s.bg(rgb(palette.wash)))
                            .on_click(listener(cx, Action::Scene(scene)))
                            .child(if self.scene == scene {
                                icon("check", 14., ACCENT).opacity(1.)
                            } else {
                                icon("check", 14., ACCENT).opacity(0.)
                            })
                            .child(label)
                    }),
            )
    }
}

fn listener(
    cx: &Context<BrowserWindow>,
    action: Action,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |browser, _, _, cx| {
        browser.sidebar.apply(action);
        cx.notify();
    })
}
