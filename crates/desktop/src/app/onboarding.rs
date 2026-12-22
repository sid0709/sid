mod art;
mod view;

use std::{fs, io, path::Path};

use browser_core::Theme;
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, PathPromptOptions, TitlebarOptions, Window,
    WindowBounds, WindowOptions, px, size,
};

use crate::{
    locale::t,
    profile_picker::import::sources::{self, Imported, Source},
    window::{demo_data, drag},
};

use super::{Profiles, browser::profile_store, install_close_handler, open_browser};

const PENDING: &str = "onboarding-pending";

pub(super) fn show_if_needed(cx: &mut App) -> bool {
    let state = cx.global::<Profiles>();
    if let Some(handle) = state.onboarding
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return true;
    }
    let root = &cx.global::<Profiles>().root;
    if demo_data() || !is_first_run(root) {
        return false;
    }
    let pending = root.join(PENDING);
    if let Err(error) = fs::create_dir_all(root).and_then(|()| fs::File::create(pending)) {
        eprintln!("Sid: could not begin setup: {error}");
        return false;
    }
    let bounds = Bounds::centered(None, size(px(960.), px(600.)), cx);
    match cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.), px(520.))),
            titlebar: Some(TitlebarOptions {
                title: Some(t("Welcome to Sid").into()),
                appears_transparent: cfg!(target_os = "macos"),
                traffic_light_position: super::window_buttons::position(),
            }),
            app_id: super::linux_app_id(),
            ..Default::default()
        },
        |window, cx| {
            #[cfg(target_os = "windows")]
            super::capture::apply_new_window(window, cx);
            install_close_handler(window, cx, |_| {});
            cx.new(|cx| Onboarding::new(window, cx))
        },
    ) {
        Ok(handle) => {
            cx.global_mut::<Profiles>().onboarding = Some(handle);
            true
        }
        Err(error) => {
            eprintln!("Sid: could not open setup: {error}");
            false
        }
    }
}

fn is_first_run(root: &Path) -> bool {
    root.join(PENDING).exists()
        || ![
            "browser.json",
            "profiles.json",
            "session.json",
            "history.jsonl",
        ]
        .iter()
        .any(|file| root.join(file).exists())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Appearance,
    Bookmarks,
}

impl Step {
    fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Appearance => 1,
            Self::Bookmarks => 2,
        }
    }
}

pub(super) struct Onboarding {
    step: Step,
    transition: usize,
    focus: FocusHandle,
    theme: Theme,
    horizontal_tabs: bool,
    sources: Option<Vec<Source>>,
    show_sources: bool,
    importing: bool,
    imported: Option<Imported>,
    import_error: Option<&'static str>,
    save_error: bool,
    _drag: drag::Adopted,
}

impl Onboarding {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        Self {
            step: Step::Welcome,
            transition: 0,
            focus,
            theme: Theme::System,
            horizontal_tabs: true,
            sources: None,
            show_sources: false,
            importing: false,
            imported: None,
            import_error: None,
            save_error: false,
            _drag: drag::adopt(window),
        }
    }

    fn set_step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        self.transition += 1;
        self.save_error = false;
        window.focus(&self.focus);
        cx.notify();
        if step == Step::Bookmarks && self.sources.is_none() {
            self.sources = Some(Vec::new());
            let discovered = cx.background_spawn(async {
                sources::discover()
                    .into_iter()
                    .filter(|source| source.bookmarks.is_some())
                    .collect()
            });
            cx.spawn_in(window, async move |view, cx| {
                let sources = discovered.await;
                let _ = view.update_in(cx, |view, _, cx| {
                    view.sources = Some(sources);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Welcome => {}
            Step::Appearance => self.set_step(Step::Welcome, window, cx),
            Step::Bookmarks => self.set_step(Step::Appearance, window, cx),
        }
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Welcome => self.set_step(Step::Appearance, window, cx),
            Step::Appearance => self.set_step(Step::Bookmarks, window, cx),
            Step::Bookmarks if !self.importing => self.finish(false, window, cx),
            Step::Bookmarks => {}
        }
    }

    fn finish(&mut self, skip: bool, window: &mut Window, cx: &mut Context<Self>) {
        let result = self
            .save_setup(skip, cx)
            .and_then(|()| open_browser(Some(0), Vec::new(), cx));
        match result {
            Ok(()) => window.remove_window(),
            Err(error) => {
                eprintln!("Sid: could not finish setup: {error}");
                self.save_error = true;
                cx.notify();
            }
        }
    }

    fn save_setup(&self, skip: bool, cx: &mut App) -> io::Result<()> {
        let store = profile_store(0, cx);
        let folder = super::profile_folder(0, cx);
        let mut profile = store.profile();
        if !skip {
            profile.theme = self.theme;
            profile.horizontal_tabs = self.horizontal_tabs;
            if let Some(imported) = &self.imported {
                profile.import_browser_data(
                    imported.name.clone(),
                    imported.bookmarks.clone(),
                    Vec::new(),
                );
                crate::icons::bring_site_icons(&folder, &imported.icons);
            }
        }
        store.finish_setup(profile)?;
        let pending = cx.global::<Profiles>().root.join(PENDING);
        match fs::remove_file(pending) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.importing = true;
        self.import_error = None;
        cx.notify();
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("Choose a bookmarks export").into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let selected = selection.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.importing = false;
                match selected {
                    Ok(Ok(Some(mut paths))) if paths.len() == 1 => {
                        view.read_bookmarks(Source::from_file(paths.remove(0)), window, cx);
                    }
                    Ok(Ok(_)) => {}
                    _ => view.import_error = Some(t("Sid couldn’t open the file picker.")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn read_bookmarks(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        if self.importing {
            return;
        }
        self.importing = true;
        self.import_error = None;
        cx.notify();
        let read = cx.background_spawn(async move { source.read(true, false) });
        cx.spawn_in(window, async move |view, cx| {
            let imported = read.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.importing = false;
                if !imported.errors.is_empty() {
                    view.import_error =
                        Some(t("Sid couldn’t read those bookmarks. Try another source."));
                } else if imported.bookmarks.is_empty() {
                    view.import_error = Some(t("There are no bookmarks in that source."));
                } else {
                    view.imported = Some(imported);
                    view.show_sources = false;
                    if view.step == Step::Bookmarks {
                        window.focus(&view.focus);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_only_offers_welcome_for_new_or_unfinished_installs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(is_first_run(root));
        let established = root.join("browser.json");
        fs::File::create(&established).unwrap();
        assert!(!is_first_run(root));

        let pending = root.join(PENDING);
        fs::File::create(&pending).unwrap();
        assert!(is_first_run(root));
        fs::remove_file(pending).unwrap();
        assert!(!is_first_run(root));
    }
}
