//! Refresh the selected mission during model calls and other long waits. Never queue
//! captures behind a stalled renderer or replace a newer observation with an old frame.
use crate::{sidebar::agent::preview, window::BrowserWindow};
use browser_core::TabId;
use gpui::{AppContext, Context, Timer, Window};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Capture {
    last: Option<(u64, TabId, Instant)>,
    pending: bool,
}

impl Capture {
    fn begin(&mut self, serial: u64, tab: TabId, now: Instant) -> bool {
        if let Some((key, last_tab, started)) = self.last
            && (self.pending
                || ((serial, tab) == (key, last_tab)
                    && now.duration_since(started) < Duration::from_secs(1)))
        {
            return false;
        }
        self.last = Some((serial, tab, now));
        self.pending = true;
        true
    }
}

impl BrowserWindow {
    fn preview_target(&self, cx: &Context<Self>) -> Option<(u64, TabId)> {
        let key = self.agent.as_ref()?.read(cx).preview_key()?;
        let tab = self.sidebar.running_tab(key)?;
        (self.full.has(key) && self.engine.is_parked(tab)).then_some((key, tab))
    }

    pub(crate) fn poll_full_preview(
        &mut self,
        visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_gone_previews(window);
        if !visible || !window.is_window_active() {
            if self.full.live.last.is_some() {
                self.full.live = Capture::default();
            }
            return;
        }
        let Some((serial, tab)) = self.preview_target(cx) else {
            return;
        };
        let started = Instant::now();
        if !self.full.live.begin(serial, tab, started) {
            return;
        }
        let previous = self.full.previews.get(&serial).map(|(_, look)| *look);
        // The window's picture of the tab is the screen's pixels: the page's CSS pixels are that many fewer.
        let scale = window.scale_factor();
        let (tx, rx) = mpsc::channel();
        self.engine
            .page_request(tab, engine_cef::PageRequest::Screenshot, tx);
        cx.spawn_in(window, async move |view, cx| {
            let image = loop {
                match rx.try_recv() {
                    Ok(Ok(value)) => {
                        break cx
                            .background_spawn(async move {
                                let data = value["data"].as_str()?;
                                preview(&format!("data:image/jpeg;base64,{data}"), scale)
                            })
                            .await;
                    }
                    Err(mpsc::TryRecvError::Empty)
                        if started.elapsed() < Duration::from_secs(3) =>
                    {
                        Timer::after(Duration::from_millis(40)).await;
                    }
                    _ => break None,
                }
            };
            let _ = view.update_in(cx, |browser, window, cx| {
                if browser.full.live.last != Some((serial, tab, started)) {
                    return;
                }
                browser.full.live.pending = false;
                if let Some(image) = image
                    && browser.full_agent
                    && window.is_window_active()
                    && browser.preview_target(cx) == Some((serial, tab))
                    && browser.full.previews.get(&serial).map(|(_, look)| *look) == previous
                {
                    browser.full.looks += 1;
                    if let Some((old, _)) = browser
                        .full
                        .previews
                        .insert(serial, (image, browser.full.looks))
                    {
                        for image in old.images() {
                            let _ = window.drop_image(image);
                        }
                    }
                    browser.sync_full_missions(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[test]
fn refresh_waits_for_the_last_frame_and_observes_the_cadence() {
    let mut capture = Capture::default();
    let now = Instant::now();
    let tab = browser_core::Tabs::default().reserve_id();
    assert!(capture.begin(1, tab, now));
    assert!(!capture.begin(1, tab, now + Duration::from_secs(2)));
    capture.pending = false;
    assert!(!capture.begin(1, tab, now + Duration::from_millis(900)));
    assert!(capture.begin(1, tab, now + Duration::from_secs(1)));
}
