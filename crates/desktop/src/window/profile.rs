use std::{path::PathBuf, sync::mpsc, thread};

use browser_core::{Bookmark, Link, NEW_TAB, Profile, ProfileFiles, Tabs};

pub(crate) struct ProfileWriter {
    sender: Option<mpsc::Sender<Profile>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl ProfileWriter {
    pub(crate) fn new(path: PathBuf) -> Self {
        let (sender, inbox) = mpsc::channel::<Profile>();
        let worker = thread::spawn(move || {
            let mut files = ProfileFiles::default();
            while let Ok(mut profile) = inbox.recv() {
                for update in inbox.try_iter() {
                    profile = update;
                }
                if let Err(error) = profile.save_to(&path, &mut files) {
                    eprintln!("Sid: could not save browser profile: {error}");
                }
            }
        });
        Self {
            sender: Some(sender),
            worker: Some(worker),
        }
    }

    pub(crate) fn save(&self, profile: &Profile) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(profile.clone());
        }
    }
}

impl Drop for ProfileWriter {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

const GITHUB: &str = "https://github.com/";
const LINEAR: &str = "https://linear.app/";
const YOUTUBE: &str = "https://www.youtube.com/";
const WIKI: &str = "https://en.wikipedia.org/wiki/Sloth";
const FIGMA: &str = "https://www.figma.com/design/";
const MDN: &str = "https://developer.mozilla.org/en-US/docs/Web/CSS/box-shadow";
const HN: &str = "https://news.ycombinator.com/";
const FLIGHTS: &str = "https://www.google.com/travel/flights";

/// Whether a first run gets the sample tabs and bookmarks, for demos and screenshots:
/// `SID_DEMO=1`. A first run otherwise starts with an empty library and the start page.
pub(crate) fn demo_data() -> bool {
    std::env::var_os("SID_DEMO").is_some_and(|value| value == "1")
}

pub(crate) fn initial_tabs(day: i32) -> Tabs {
    let mut tabs = Tabs::default();
    for (title, url) in [("GitHub", GITHUB), ("Linear", LINEAR), ("YouTube", YOUTUBE)] {
        tabs.open_page(url.into(), title.into(), true);
    }
    let start = tabs.open(NEW_TAB.into());
    tabs.open_page(WIKI.into(), "Sloth — Wikipedia".into(), false);
    for (title, url) in [("Figma — Design", FIGMA), ("CSS box-shadow — MDN", MDN)] {
        let tab = tabs.open_page(url.into(), title.into(), false);
        tabs.set_group(tab, Some("Design".into()));
    }
    tabs.open_page(FLIGHTS.into(), "Google Flights".into(), false);
    tabs.mark_viewed(day - 1);
    tabs.activate(start);
    tabs
}

pub(crate) fn initial_profile() -> Profile {
    let page = |title, url| Bookmark::Page(Link::new(title, url));
    Profile {
        bookmarks: vec![
            page("GitHub", GITHUB),
            page("Linear", LINEAR),
            page("Figma", FIGMA),
            Bookmark::Folder {
                title: "References".into(),
                pages: vec![
                    Link::new("MDN Box Shadow", MDN),
                    Link::new("Sloth — Wikipedia", WIKI),
                    Link::new("Hacker News", HN),
                ],
                folders: Vec::new(),
            },
            Bookmark::Folder {
                title: "Travel".into(),
                pages: vec![Link::new("Google Flights", FLIGHTS)],
                folders: Vec::new(),
            },
            page("Wikipedia", WIKI),
        ],
        ..Profile::default()
    }
}

pub(crate) const DIALS: [(&str, &str); 7] = [
    ("GitHub", GITHUB),
    ("Wikipedia", WIKI),
    ("YouTube", YOUTUBE),
    ("Hacker News", HN),
    ("Figma", FIGMA),
    ("Linear", LINEAR),
    ("MDN", MDN),
];
