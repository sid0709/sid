//! GPUI window chrome: tabs, navigation, address bar, and the content plane.

mod view;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Corners, Entity, FocusHandle, Focusable, IntoElement, MouseButton,
    MouseDownEvent, Pixels, Render, RenderImage, ScrollWheelEvent, SharedString, Styled, Timer,
    Window, actions, canvas, deferred, div, prelude::*, px, rgb, size,
};
use image::Frame;

use crate::address::AddressBar;
use crate::child::{ChildHost, ChildSync};
use crate::history::{Tab, suggestions};
use crate::metrics::{self, BenchReport, CpuTimes, Sample};
use crate::page::{self, FrameKey};

actions!(
    browser,
    [GoBack, GoForward, Reload, FocusAddress, ToggleChild,]
);

struct CachedFrame {
    key: FrameKey,
    image: Arc<RenderImage>,
}

struct BenchRun {
    started: Instant,
    last_paint: Option<Instant>,
    cpu_start: CpuTimes,
    phase: BenchPhase,
    samples: Vec<Sample>,
    rss_kb: Vec<u64>,
    finished: bool,
    pump_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BenchPhase {
    Steady,
    Narrow,
    Wide,
    Finish,
}

impl BenchPhase {
    fn name(self) -> &'static str {
        match self {
            BenchPhase::Steady => "steady",
            BenchPhase::Narrow => "narrow",
            BenchPhase::Wide => "wide",
            BenchPhase::Finish => "finish",
        }
    }
}

pub struct Browser {
    address: Entity<AddressBar>,
    focus: FocusHandle,
    tabs: Vec<Tab>,
    active: usize,
    suggestions_open: bool,
    suppress_suggestions: bool,
    last_query: String,
    scroll: i32,
    show_child: bool,
    child: ChildHost,
    child_status: SharedString,
    frame: Option<CachedFrame>,
    hud_prep_us: u128,
    hud_frame_us: u128,
    hud_size: SharedString,
    hud_frames: u64,
    reload_count: u64,
    bench: Option<BenchRun>,
    note: SharedString,
}

impl Browser {
    pub fn new(
        cx: &mut Context<Self>,
        address: Entity<AddressBar>,
        show_child: bool,
        bench: bool,
    ) -> Self {
        let initial = address.read(cx).text().to_string();
        Self {
            address,
            focus: cx.focus_handle(),
            tabs: vec![
                Tab::new(initial),
                Tab::new("https://www.wikipedia.org"),
                Tab::new("about:integration"),
            ],
            active: 0,
            suggestions_open: false,
            suppress_suggestions: false,
            last_query: String::new(),
            scroll: 0,
            show_child,
            child: ChildHost::new(),
            child_status: "Native child is off.".into(),
            frame: None,
            hud_prep_us: 0,
            hud_frame_us: 0,
            hud_size: "—".into(),
            hud_frames: 0,
            reload_count: 0,
            bench: bench.then(|| BenchRun {
                started: Instant::now(),
                last_paint: None,
                cpu_start: CpuTimes::now(),
                phase: BenchPhase::Steady,
                samples: Vec::new(),
                rss_kb: Vec::new(),
                finished: false,
                pump_started: false,
            }),
            note: "Content path: CPU BGRA copied into a GPUI sprite. Chromium is not linked."
                .into(),
        }
    }

    pub fn focus_address(&mut self, _: &FocusAddress, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.address.focus_handle(cx));
        self.suppress_suggestions = false;
        self.suggestions_open = true;
        cx.notify();
    }

    fn go_back(&mut self, _: &GoBack, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs[self.active].go_back() {
            self.sync_address(cx);
        }
    }

    fn go_forward(&mut self, _: &GoForward, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs[self.active].go_forward() {
            self.sync_address(cx);
        }
    }

    fn reload(&mut self, _: &Reload, _: &mut Window, cx: &mut Context<Self>) {
        self.reload_count = self.reload_count.saturating_add(1);
        self.scroll = 0;
        cx.notify();
    }

    fn toggle_child(&mut self, _: &ToggleChild, _: &mut Window, cx: &mut Context<Self>) {
        self.show_child = !self.show_child;
        cx.notify();
    }

    fn on_scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(48.)).y.to_f64();
        self.scroll = self.scroll.saturating_add(-delta as i32);
        cx.notify();
    }

    fn activate_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.tabs.len() {
            self.active = index;
            self.scroll = 0;
            self.sync_address(cx);
        }
    }

    fn navigate_to(&mut self, raw: String, cx: &mut Context<Self>) {
        self.tabs[self.active].navigate(raw);
        self.scroll = 0;
        self.suggestions_open = false;
        self.suppress_suggestions = true;
        self.sync_address(cx);
    }

    fn sync_address(&mut self, cx: &mut Context<Self>) {
        let url = self.tabs[self.active].url.clone();
        self.last_query = url.clone();
        self.address
            .update(cx, |address, cx| address.set_text(url, cx));
        cx.notify();
    }

    fn submit(&mut self, _: &crate::address::Submit, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.address.read(cx).text().to_string();
        self.navigate_to(text, cx);
    }

    fn close_overlay(
        &mut self,
        _: &crate::address::CloseOverlay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.suppress_suggestions = true;
        self.suggestions_open = false;
        window.focus(&self.focus);
        cx.notify();
    }

    fn paint_page(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let paint_started = Instant::now();
        self.ensure_bench_pump(window, cx);

        let scale = window.scale_factor().max(1.0);
        let logical_w = (bounds.size.width.to_f64() * f64::from(scale))
            .round()
            .max(1.0) as u32;
        let logical_h = (bounds.size.height.to_f64() * f64::from(scale))
            .round()
            .max(1.0) as u32;
        let (width, height, capped) = page::upload_size(logical_w, logical_h);
        let url = self.tabs[self.active].url.clone();
        let key = FrameKey {
            width,
            height,
            scroll: self.scroll,
            seed: page::seed_for(&url),
        };

        let prep = Instant::now();
        let cache_hit = self.frame.as_ref().is_some_and(|frame| frame.key == key);
        if !cache_hit {
            let buffer = page::render_bgra(width, height, key.scroll, key.seed);
            let image = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));
            if let Some(previous) = self.frame.replace(CachedFrame {
                key,
                image: image.clone(),
            }) {
                window.drop_image(previous.image).ok();
            }
        }
        let prep_us = if cache_hit {
            0
        } else {
            prep.elapsed().as_micros()
        };

        let painted = self.frame.as_ref().and_then(|frame| {
            window
                .paint_image(bounds, Corners::default(), frame.image.clone(), 0, false)
                .ok()
        });

        let child = self.child.sync(window, bounds, self.show_child);
        self.child_status = match child {
            ChildSync::Hidden => "Native child is off. Page pixels are a GPUI image, so the suggestion list can paint over them.".into(),
            ChildSync::Placed { width, height } => format!(
                "Blue strip is a real NSView child of the GPUI view, {width:.0}×{height:.0} pt. GPUI 0.2.2 does not cut a hole in the Metal layer."
            ).into(),
            ChildSync::Unsupported => "This OS build of GPUI 0.2.2 exposes no child-view host. The strip was not created.".into(),
            ChildSync::Failed(reason) => format!("Native child failed: {reason}").into(),
        };

        self.hud_prep_us = prep_us;
        self.hud_frame_us = paint_started.elapsed().as_micros();
        self.hud_frames = self.hud_frames.saturating_add(1);
        self.hud_size = format!("{width}×{height}{}", if capped { " capped" } else { "" }).into();
        if painted.is_none() {
            self.note = "paint_image failed. The sprite atlas rejected this frame.".into();
        }

        self.record_sample(width, height, prep_us, paint_started);
    }

    /// GPUI only draws another frame when something invalidates the view.
    /// A paint callback that asks for the next frame does not keep this window
    /// in that cycle, so the timed run is driven by an 8 ms timer instead.
    fn ensure_bench_pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bench) = self.bench.as_mut() else {
            return;
        };
        if bench.pump_started {
            return;
        }
        bench.pump_started = true;
        bench.started = Instant::now();
        bench.cpu_start = CpuTimes::now();
        bench.last_paint = None;
        let entity = cx.entity();
        window
            .spawn(cx, async move |cx| {
                loop {
                    Timer::after(Duration::from_millis(8)).await;
                    let stop = cx
                        .update(|window, app| {
                            entity.update(app, |browser, cx| browser.pump_bench(window, cx))
                        })
                        .unwrap_or(true);
                    if stop {
                        break;
                    }
                }
            })
            .detach();
    }

    fn pump_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.advance_bench(window);
        if self
            .bench
            .as_ref()
            .is_some_and(|bench| bench.phase == BenchPhase::Finish)
        {
            self.finish_bench(window, cx);
            return true;
        }
        self.scroll = self.scroll.wrapping_add(8);
        cx.notify();
        false
    }

    fn advance_bench(&mut self, window: &mut Window) {
        let elapsed = self
            .bench
            .as_ref()
            .map(|bench| bench.started.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let phase = self.bench.as_ref().map(|bench| bench.phase);
        let Some(phase) = phase else {
            return;
        };
        match phase {
            BenchPhase::Steady if elapsed >= 1.8 => {
                window.resize(size(px(780.), px(560.)));
                if let Some(bench) = self.bench.as_mut() {
                    bench.phase = BenchPhase::Narrow;
                }
            }
            BenchPhase::Steady => {}
            BenchPhase::Narrow if elapsed >= 2.8 => {
                window.resize(size(px(1280.), px(860.)));
                if let Some(bench) = self.bench.as_mut() {
                    bench.phase = BenchPhase::Wide;
                }
            }
            BenchPhase::Narrow => {}
            BenchPhase::Wide if elapsed >= 4.0 => {
                if let Some(bench) = self.bench.as_mut() {
                    bench.phase = BenchPhase::Finish;
                }
            }
            BenchPhase::Wide => {}
            BenchPhase::Finish => {}
        }
    }

    fn record_sample(&mut self, width: u32, height: u32, prep_us: u128, now: Instant) {
        let Some(bench) = self.bench.as_mut() else {
            return;
        };
        if matches!(bench.phase, BenchPhase::Finish) {
            return;
        }
        let interval_ms = bench
            .last_paint
            .map(|previous| now.saturating_duration_since(previous).as_secs_f64() * 1000.0);
        bench.last_paint = Some(now);
        if bench.samples.len() % 20 == 0
            && let Some(rss) = metrics::resident_kb()
        {
            bench.rss_kb.push(rss);
        }
        let Some(interval_ms) = interval_ms else {
            return;
        };
        bench.samples.push(Sample {
            phase: bench.phase.name(),
            interval_ms,
            prep_us,
            width,
            height,
            bytes: width as usize * height as usize * 4,
        });
    }

    fn finish_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bench) = self.bench.as_mut() else {
            return;
        };
        bench.finished = true;
        let wall_seconds = bench.started.elapsed().as_secs_f64();
        let cpu_seconds = (CpuTimes::now().total() - bench.cpu_start.total()).max(0.0);
        let samples = bench.samples.clone();
        let rss = bench.rss_kb.clone();
        let gpu = window.gpu_specs().map(|specs| format!("{specs:?}"));
        let profiler = metrics::display_profiler_text();
        let report: BenchReport =
            metrics::summarize(&samples, wall_seconds, cpu_seconds, rss, gpu, profiler);
        match serde_json::to_string_pretty(&report) {
            Ok(json) => {
                if let Err(error) = std::fs::write("bench-results.json", &json) {
                    eprintln!("failed to write bench-results.json: {error}");
                }
                println!("{json}");
            }
            Err(error) => eprintln!("failed to encode the bench report: {error}"),
        }
        window.on_next_frame(|_, cx| cx.quit());
        cx.notify();
    }
}

impl Focusable for Browser {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
