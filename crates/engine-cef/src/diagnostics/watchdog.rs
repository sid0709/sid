//! Watches the main thread from a thread of its own. Sid runs Chromium's work on the main thread
//! between its own updates (`Runtime::run`), which tells apart the two ways the main thread stops
//! answering:
//! - Chromium's work does not return: a loop of its own runs inside it, as a native menu's does. A
//!   page's `<select>` held it 45 seconds on 2026-12-20 while the agent waited for the page.
//! - Sid's loop does not come back to run Chromium's work at all: Sid's own code is busy.
//!
//! After two seconds of the first a line says so, with the native menus open and how often Sid's
//! loop ran inside it; after five the main thread's stack is written (Apple silicon), and every
//! thirty seconds a line says it still holds. The second is said at five seconds with the stack,
//! unless the stack shows the main thread only waiting for macOS to wake it, as when App Nap holds
//! Sid's timers back while it is out of sight. A gap in the watchdog's own sleep (the Mac slept)
//! is said and not counted.

use std::{
    sync::atomic::{AtomicU32, AtomicU64, Ordering},
    thread,
    time::Duration,
};

use super::{line, uptime_ms};

/// How deep the main thread is in Chromium's work: more than one when Sid's loop ran it again from
/// inside a loop of Chromium's.
static DEPTH: AtomicU32 = AtomicU32::new(0);
/// When the outermost run of Chromium's work began, and when the last one ended (`uptime_ms`).
static ENTERED: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
/// The runs of Chromium's work begun inside the outermost one.
static NESTED: AtomicU64 = AtomicU64::new(0);

const WAKE: Duration = Duration::from_millis(250);
/// A wake this much later than asked: the Mac slept, or the process was stopped.
const SLEPT_MS: u64 = 5_000;
const ENGINE_WARN_MS: u64 = 2_000;
const STACK_MS: u64 = 5_000;
const LOOP_WARN_MS: u64 = 5_000;
const STILL_MS: u64 = 30_000;

/// Held while Chromium's work runs (`Runtime::run`).
pub(crate) struct Pump;

pub(crate) fn pump() -> Pump {
    let now = uptime_ms();
    if DEPTH.fetch_add(1, Ordering::SeqCst) == 0 {
        NESTED.store(0, Ordering::SeqCst);
        ENTERED.store(now, Ordering::SeqCst);
    } else {
        NESTED.fetch_add(1, Ordering::SeqCst);
    }
    Pump
}

impl Drop for Pump {
    fn drop(&mut self) {
        if DEPTH.fetch_sub(1, Ordering::SeqCst) == 1 {
            LEFT.store(uptime_ms(), Ordering::SeqCst);
        }
    }
}

/// What the watchdog reads each time it wakes, all in `uptime_ms`.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Reading {
    pub(super) now: u64,
    pub(super) depth: u32,
    pub(super) entered: u64,
    pub(super) left: u64,
    pub(super) nested: u64,
    pub(super) menus: u32,
    pub(super) menu_since: u64,
}

#[derive(Debug, PartialEq)]
pub(super) enum Event {
    Slept {
        ms: u64,
    },
    EngineHeld {
        ms: u64,
        nested: u64,
        menus: u32,
        menu_ms: u64,
    },
    EngineStack,
    EngineStill {
        ms: u64,
    },
    EngineBack {
        ms: u64,
        nested: u64,
    },
    LoopHeld {
        ms: u64,
    },
    LoopStill {
        ms: u64,
    },
    LoopBack {
        ms: u64,
    },
}

struct Held {
    since: u64,
    stacked: bool,
    said: u64,
    /// Only waiting for macOS to wake it: nothing more is said of it.
    quiet: bool,
}

#[derive(Default)]
pub(super) struct Watch {
    woke: Option<u64>,
    /// Nothing before this counts: the watchdog slept past it.
    rested: u64,
    engine: Option<Held>,
    main_loop: Option<Held>,
}

impl Watch {
    pub(super) fn step(&mut self, reading: Reading) -> Vec<Event> {
        let Reading {
            now,
            depth,
            entered,
            left,
            nested,
            menus,
            menu_since,
        } = reading;
        let mut events = Vec::new();
        if let Some(woke) = self.woke
            && now.saturating_sub(woke) > SLEPT_MS
        {
            events.push(Event::Slept { ms: now - woke });
            self.engine = None;
            self.main_loop = None;
            self.rested = now;
        }
        self.woke = Some(now);
        if depth > 0 {
            let since = entered.max(self.rested);
            let held = now.saturating_sub(since);
            match &mut self.engine {
                None if held >= ENGINE_WARN_MS => {
                    self.engine = Some(Held {
                        since,
                        stacked: false,
                        said: now,
                        quiet: false,
                    });
                    let menu_ms = if menus > 0 {
                        now.saturating_sub(menu_since)
                    } else {
                        0
                    };
                    events.push(Event::EngineHeld {
                        ms: held,
                        nested,
                        menus,
                        menu_ms,
                    });
                }
                Some(engine) => {
                    if !engine.stacked && held >= STACK_MS {
                        engine.stacked = true;
                        events.push(Event::EngineStack);
                    }
                    if now.saturating_sub(engine.said) >= STILL_MS {
                        engine.said = now;
                        events.push(Event::EngineStill { ms: held });
                    }
                }
                None => {}
            }
        } else if let Some(engine) = self.engine.take() {
            events.push(Event::EngineBack {
                ms: left.saturating_sub(engine.since),
                nested,
            });
        }
        match &mut self.main_loop {
            Some(main_loop) if depth > 0 || left > main_loop.since => {
                let back = if depth > 0 { entered } else { left };
                if !main_loop.quiet {
                    events.push(Event::LoopBack {
                        ms: back.saturating_sub(main_loop.since),
                    });
                }
                self.main_loop = None;
            }
            Some(main_loop) => {
                if !main_loop.quiet && now.saturating_sub(main_loop.said) >= STILL_MS {
                    main_loop.said = now;
                    events.push(Event::LoopStill {
                        ms: now.saturating_sub(main_loop.since),
                    });
                }
            }
            // `left` is 0 until Chromium's work first ran: Sid is still starting.
            None if depth == 0 && left > 0 => {
                let since = left.max(self.rested);
                let held = now.saturating_sub(since);
                if held >= LOOP_WARN_MS {
                    self.main_loop = Some(Held {
                        since,
                        stacked: true,
                        said: now,
                        quiet: false,
                    });
                    events.push(Event::LoopHeld { ms: held });
                }
            }
            None => {}
        }
        events
    }

    /// The main thread was only waiting: the rest of this stop is not said.
    fn quiet_loop(&mut self) {
        if let Some(main_loop) = &mut self.main_loop {
            main_loop.quiet = true;
        }
    }
}

/// Starts the watchdog's thread. Once, as the log opens.
pub(super) fn start() {
    let _ = thread::Builder::new()
        .name("sid-watchdog".to_owned())
        .spawn(|| {
            let mut watch = Watch::default();
            loop {
                thread::sleep(WAKE);
                for event in watch.step(read()) {
                    report(event, &mut watch);
                }
            }
        });
}

fn read() -> Reading {
    #[cfg(target_os = "macos")]
    let (menus, menu_since) = (
        super::macos::MENUS_OPEN.load(Ordering::Relaxed),
        super::macos::MENU_SINCE_MS.load(Ordering::Relaxed),
    );
    #[cfg(not(target_os = "macos"))]
    let (menus, menu_since) = (0, 0);
    Reading {
        now: uptime_ms(),
        depth: DEPTH.load(Ordering::SeqCst),
        entered: ENTERED.load(Ordering::SeqCst),
        left: LEFT.load(Ordering::SeqCst),
        nested: NESTED.load(Ordering::SeqCst),
        menus,
        menu_since,
    }
}

fn seconds(ms: u64) -> f64 {
    ms as f64 / 1000.0
}

fn report(event: Event, watch: &mut Watch) {
    let text = match event {
        Event::Slept { ms } => format!(
            "the watchdog woke {:.1} s late: the Mac slept or Sid was stopped; that time is not counted",
            seconds(ms)
        ),
        Event::EngineHeld {
            ms,
            nested,
            menus,
            menu_ms,
        } => {
            let menu = if menus > 0 {
                format!(
                    "; a native menu has been open {:.1} s and runs its own loop in it",
                    seconds(menu_ms)
                )
            } else {
                String::new()
            };
            format!(
                "Chromium's work on the main thread has not returned for {:.1} s{menu}; Sid's loop \
                 ran {nested} times inside it",
                seconds(ms)
            )
        }
        Event::EngineStack => return stack("Chromium's work holds the main thread", watch, false),
        Event::EngineStill { ms } => {
            format!(
                "Chromium's work still has not returned after {:.0} s",
                seconds(ms)
            )
        }
        Event::EngineBack { ms, nested } => format!(
            "Chromium's work returned after {:.1} s; Sid's loop ran {nested} times inside it",
            seconds(ms)
        ),
        Event::LoopHeld { ms } => {
            return stack(
                &format!(
                    "Sid's loop has not run Chromium's work for {:.1} s",
                    seconds(ms)
                ),
                watch,
                true,
            );
        }
        Event::LoopStill { ms } => {
            format!(
                "Sid's loop still has not run Chromium's work after {:.0} s",
                seconds(ms)
            )
        }
        Event::LoopBack { ms } => format!(
            "Sid's loop ran Chromium's work again after {:.1} s",
            seconds(ms)
        ),
    };
    line("hang", &text);
}

/// Writes `what` and the main thread's stack. For Sid's loop, a stack that only waits for macOS to
/// wake it is no stop: nothing is written of it.
fn stack(what: &str, watch: &mut Watch, of_loop: bool) {
    #[cfg(target_os = "macos")]
    let frames = super::macos::stack::main_thread();
    #[cfg(not(target_os = "macos"))]
    let frames: Option<Vec<String>> = None;
    let Some(frames) = frames else {
        line(
            "hang",
            &format!("{what}; its stack cannot be read on this computer"),
        );
        return;
    };
    if of_loop && waits_for_events(&frames) {
        watch.quiet_loop();
        return;
    }
    line(
        "hang",
        &format!("{what}; the main thread's stack, innermost first:"),
    );
    for (index, frame) in frames.iter().enumerate() {
        line("hang", &format!("#{index} {frame}"));
    }
}

/// The main thread sits in the run loop's wait for the next event or timer.
fn waits_for_events(frames: &[String]) -> bool {
    let top: Vec<&String> = frames.iter().take(8).collect();
    top.iter().any(|frame| frame.contains("mach_msg"))
        && top.iter().any(|frame| {
            frame.contains("CFRunLoopServiceMachPort") || frame.contains("CFRunLoopRun")
        })
}

#[cfg(test)]
mod tests;
