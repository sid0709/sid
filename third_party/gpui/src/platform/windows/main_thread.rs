//! Sid: how the main thread is shared between GPUI's tasks, its frames and what else runs on it.
//!
//! In Sid that is Chromium's work: a task runs it (`CefDoMessageLoopWork`), and it is a message loop
//! of its own, which takes GPUI's messages too and returns only once it finds neither a message nor
//! work. Two things of upstream's made that a trap (seen 2026-12-24 on a display of 240 Hz):
//!
//! - The tasks that wait were all taken off the queue before the first of them ran. While
//!   Chromium's work ran, the ones after it could not, for as long as it took: the strip of tabs
//!   was pressed and drawn, and the page under it stayed the one of the tab before.
//! - Every window was drawn at every refresh of the display. Frames that take as long as a refresh
//!   leave no moment without a message, so Chromium's work did not return: for up to 22 seconds,
//!   354 seconds of a session of 43 minutes.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use async_task::Runnable;

/// Runs the tasks that wait for the main thread. Each is taken off the queue as its turn comes: a
/// message loop that one of them runs finds the others there, by the messages they were posted
/// with, and runs them. No more run than waited at first, so that tasks which make new ones leave
/// the message loop its turn.
pub(crate) fn run_waiting_tasks(waiting: &flume::Receiver<Runnable>) {
    for _ in 0..waiting.len() {
        let Ok(task) = waiting.try_recv() else {
            return;
        };
        task.run();
    }
}

/// The longest a window waits for its next frame: one frame that took long (a font that was read, a
/// menu's loop that ran inside it) does not stop the picture.
const LONGEST_REST: Duration = Duration::from_millis(50);
/// A window that drew no frame for so long takes no time of the others.
const STILL_DRAWS: Duration = Duration::from_millis(250);

/// The last frame of a window.
struct Frame {
    window: isize,
    took: Duration,
    ended: Instant,
}

/// When the windows may draw: their frames together take at most half of the main thread's time. A
/// frame put off is drawn at one of the next refreshes, for which every window is asked again.
#[derive(Default)]
struct FramePace {
    last: Vec<Frame>,
}

impl FramePace {
    fn may_draw(&self, window: isize, now: Instant) -> bool {
        let Some(own) = self.last.iter().find(|frame| frame.window == window) else {
            return true;
        };
        let all: Duration = self
            .last
            .iter()
            .filter(|frame| now.saturating_duration_since(frame.ended) < STILL_DRAWS)
            .map(|frame| frame.took)
            .sum();
        // One frame of each window in twice the time they take together, counted from the start of
        // this one's last.
        let rest = (all * 2).saturating_sub(own.took).min(LONGEST_REST);
        now.saturating_duration_since(own.ended) >= rest
    }

    fn drew(&mut self, window: isize, began: Instant, ended: Instant) {
        self.last.retain(|frame| {
            frame.window != window && ended.saturating_duration_since(frame.ended) < STILL_DRAWS
        });
        self.last.push(Frame {
            window,
            took: ended.saturating_duration_since(began),
            ended,
        });
    }
}

thread_local! {
    static PACE: RefCell<FramePace> = RefCell::default();
}

/// Whether `window` may draw its next frame now, or leaves the main thread to the rest of the app.
pub(crate) fn may_draw(window: isize) -> bool {
    PACE.with_borrow(|pace| pace.may_draw(window, Instant::now()))
}

/// `window` drew a frame, which began at `began`.
pub(crate) fn drew(window: isize, began: Instant) {
    PACE.with_borrow_mut(|pace| pace.drew(window, began, Instant::now()));
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::*;

    const REFRESH: Duration = Duration::from_micros(4_167);

    /// How many frames a second the windows draw, and the share of the time that takes, when each
    /// always has something to draw and its frame takes `took`.
    fn drawn(windows: &[Duration]) -> (Vec<u32>, f64) {
        let mut pace = FramePace::default();
        let start = Instant::now();
        let (mut now, mut busy) = (start, Duration::ZERO);
        let mut frames = vec![0; windows.len()];
        let mut refresh = start;
        while now < start + Duration::from_secs(1) {
            for (window, took) in windows.iter().enumerate() {
                if pace.may_draw(window as isize, now) {
                    pace.drew(window as isize, now, now + *took);
                    now += *took;
                    busy += *took;
                    frames[window] += 1;
                }
            }
            while refresh <= now {
                refresh += REFRESH;
            }
            now = refresh;
        }
        (frames, busy.as_secs_f64())
    }

    #[test]
    fn frames_leave_half_of_the_main_thread_to_the_rest_of_the_app() {
        // Quick frames are drawn at every refresh or nearly.
        let (frames, _) = drawn(&[Duration::from_micros(800)]);
        assert!(frames[0] >= 200, "{frames:?}");
        // Frames as long as a refresh filled the thread; and longer ones.
        for took in [4, 8, 12, 20] {
            let (frames, busy) = drawn(&[Duration::from_millis(took)]);
            assert!(busy <= 0.51, "{took} ms: {busy}");
            assert!(frames[0] >= 20, "{took} ms: {frames:?}");
        }
    }

    #[test]
    fn windows_that_draw_at_once_share_the_half() {
        let eight = Duration::from_millis(8);
        let (frames, busy) = drawn(&[eight, eight]);
        assert!(busy <= 0.55, "{busy}");
        assert!(frames.iter().all(|frames| *frames >= 20), "{frames:?}");
    }

    #[test]
    fn a_frame_that_took_long_once_does_not_stop_the_picture() {
        let mut pace = FramePace::default();
        let start = Instant::now();
        let ended = start + Duration::from_secs(2);
        pace.drew(1, start, ended);
        assert!(!pace.may_draw(1, ended + Duration::from_millis(10)));
        assert!(pace.may_draw(1, ended + LONGEST_REST));
        // A window that has not drawn yet does not wait for it.
        assert!(pace.may_draw(2, ended));
    }

    #[test]
    fn a_task_that_runs_a_message_loop_does_not_keep_the_others_from_running() {
        let (sender, waiting) = flume::unbounded::<Runnable>();
        let ran = Rc::new(Cell::new(0));
        let spawn = |work: Box<dyn Fn()>| {
            let sender = sender.clone();
            let (task, handle) = async_task::spawn_local(async move { work() }, move |task| {
                let _ = sender.send(task);
            });
            task.schedule();
            handle.detach();
        };
        // The first runs a loop of its own, which is handed the messages of those that wait.
        let (inner, seen, during) = (waiting.clone(), ran.clone(), Rc::new(Cell::new(0)));
        let noted = during.clone();
        spawn(Box::new(move || {
            run_waiting_tasks(&inner);
            noted.set(seen.get());
        }));
        for _ in 0..2 {
            let ran = ran.clone();
            spawn(Box::new(move || ran.set(ran.get() + 1)));
        }
        run_waiting_tasks(&waiting);
        assert_eq!(during.get(), 2, "they ran while the first was still running");
        assert_eq!(ran.get(), 2);
        assert!(waiting.is_empty());
    }

    #[test]
    fn a_task_that_makes_another_leaves_the_message_loop_its_turn() {
        let (sender, waiting) = flume::unbounded::<Runnable>();
        fn again(sender: flume::Sender<Runnable>, ran: Rc<Cell<u32>>) {
            let next = sender.clone();
            let (task, handle) = async_task::spawn_local(
                async move {
                    ran.set(ran.get() + 1);
                    again(next, ran);
                },
                move |task| {
                    let _ = sender.send(task);
                },
            );
            task.schedule();
            handle.detach();
        }
        let ran = Rc::new(Cell::new(0));
        again(sender, ran.clone());
        run_waiting_tasks(&waiting);
        assert_eq!(ran.get(), 1);
        run_waiting_tasks(&waiting);
        assert_eq!(ran.get(), 2);
    }
}
