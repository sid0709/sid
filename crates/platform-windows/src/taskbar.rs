//! The taskbar button of a window: download progress, and a flash that asks for attention.

use crate::{Error, Result};

/// What the taskbar button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// No progress.
    Hidden,
    /// Work of unknown length.
    Indeterminate,
    /// Green bar: `completed` of `total` units.
    Normal { completed: u64, total: u64 },
    /// Yellow bar, for work the person paused.
    Paused { completed: u64, total: u64 },
    /// Red bar, for work that failed.
    Error { completed: u64, total: u64 },
}

/// What is sent to the taskbar for a [`Progress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) state: State,
    pub(crate) completed: u64,
    pub(crate) total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    None,
    Indeterminate,
    Normal,
    Paused,
    Error,
}

impl State {
    /// The value of the matching `TBPF_*` flag.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn flag(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Indeterminate => 1,
            Self::Normal => 2,
            Self::Error => 4,
            Self::Paused => 8,
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn has_value(self) -> bool {
        matches!(self, Self::Normal | Self::Paused | Self::Error)
    }
}

impl Progress {
    /// A total of zero is raised to one and `completed` is capped at the total, so that no
    /// input is an error.
    pub(crate) fn request(self) -> Request {
        let clamp = |state, completed: u64, total: u64| {
            let total = total.max(1);
            Request {
                state,
                completed: completed.min(total),
                total,
            }
        };
        match self {
            Self::Hidden => Request {
                state: State::None,
                completed: 0,
                total: 0,
            },
            Self::Indeterminate => Request {
                state: State::Indeterminate,
                completed: 0,
                total: 0,
            },
            Self::Normal { completed, total } => clamp(State::Normal, completed, total),
            Self::Paused { completed, total } => clamp(State::Paused, completed, total),
            Self::Error { completed, total } => clamp(State::Error, completed, total),
        }
    }
}

impl Request {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn has_value(&self) -> bool {
        self.state.has_value()
    }
}

/// Shows `progress` on the taskbar button of the window. Repeating what the window already shows
/// costs nothing, so this may be called on every tick. `window` is an `HWND`.
pub fn set_progress(window: isize, progress: Progress) -> Result<()> {
    if window == 0 {
        return Err(Error::invalid("There is no window to show progress on."));
    }
    imp::set_progress(window, progress.request())
}

/// Flashes the window's taskbar button until the window comes to the foreground.
pub fn flash(window: isize) -> Result<()> {
    if window == 0 {
        return Err(Error::invalid("There is no window to flash."));
    }
    imp::flash(window)
}

#[cfg(windows)]
mod imp {
    use std::{cell::RefCell, collections::HashMap, mem::size_of};

    use windows::{
        Win32::{
            System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance},
            UI::{
                Shell::{ITaskbarList3, TBPFLAG, TaskbarList},
                WindowsAndMessaging::{FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx},
            },
        },
        core::IUnknown,
    };

    use super::Request;
    use crate::{Error, Result, native};

    /// The taskbar object of this thread, and what each window of it was last told. The COM
    /// object is released before COM is, which the field order guarantees.
    #[derive(Default)]
    struct Taskbar {
        list: Option<(ITaskbarList3, native::Com)>,
        shown: HashMap<isize, Request>,
    }

    thread_local! {
        static TASKBAR: RefCell<Taskbar> = RefCell::new(Taskbar::default());
    }

    impl Taskbar {
        fn list(&mut self) -> Result<&ITaskbarList3> {
            if self.list.is_none() {
                let com = native::Com::init(COINIT_APARTMENTTHREADED);
                // SAFETY: COM is initialised on this thread, and the class is the shell's own.
                let list: ITaskbarList3 = unsafe {
                    CoCreateInstance(&TaskbarList, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                }
                .map_err(|error| native::os("CoCreateInstance(TaskbarList)", &error))?;
                // SAFETY: the object was just created.
                unsafe { list.HrInit() }.map_err(|error| native::os("HrInit", &error))?;
                self.list = Some((list, com));
            }
            match &self.list {
                Some((list, _)) => Ok(list),
                None => Err(Error::invalid("The taskbar is not available.")),
            }
        }
    }

    pub(super) fn set_progress(window: isize, request: Request) -> Result<()> {
        TASKBAR.with(|cell| {
            // A call into the shell lets COM run other work on this thread, which could land here
            // again; that call is dropped, and the next tick asks again.
            let Ok(mut taskbar) = cell.try_borrow_mut() else {
                return Ok(());
            };
            let taskbar = &mut *taskbar;
            let before = taskbar.shown.get(&window).copied();
            // A window that shows nothing needs no call, however often it is asked.
            let unchanged = match before {
                Some(before) => before == request,
                None => request.state == super::State::None,
            };
            if unchanged {
                return Ok(());
            }
            let handle = native::hwnd(window);
            let list = taskbar.list()?;
            // SAFETY: `list` is a live ITaskbarList3 of this thread; the window handle may be
            // stale, which the call reports as an error.
            let result = unsafe {
                list.SetProgressState(handle, TBPFLAG(request.state.flag()))
                    .and_then(|()| {
                        if request.has_value() {
                            list.SetProgressValue(handle, request.completed, request.total)
                        } else {
                            Ok(())
                        }
                    })
            };
            match result {
                Ok(()) => {
                    if request.state == super::State::None {
                        taskbar.shown.remove(&window);
                    } else {
                        taskbar.shown.insert(window, request);
                    }
                    Ok(())
                }
                Err(error) => {
                    // The window may be gone, or its button not created yet: ask again later.
                    taskbar.shown.remove(&window);
                    Err(native::os("SetProgressState", &error))
                }
            }
        })
    }

    pub(super) fn flash(window: isize) -> Result<()> {
        let info = FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: native::hwnd(window),
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: u32::MAX,
            dwTimeout: 0,
        };
        // SAFETY: `info` is fully initialised and outlives the call. The result is the window's
        // previous state, not an error.
        let _ = unsafe { FlashWindowEx(&info) };
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Request;
    use crate::{Error, Result};

    pub(super) fn set_progress(_window: isize, _request: Request) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn flash(_window: isize) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_clamped_instead_of_refused() {
        let normal = Progress::Normal {
            completed: 7,
            total: 0,
        }
        .request();
        assert_eq!((normal.completed, normal.total), (1, 1));
        let over = Progress::Error {
            completed: 900,
            total: 100,
        }
        .request();
        assert_eq!((over.completed, over.total), (100, 100));
        let fine = Progress::Paused {
            completed: 25,
            total: 100,
        }
        .request();
        assert_eq!((fine.completed, fine.total), (25, 100));
    }

    #[test]
    fn states_map_to_the_taskbar_flags() {
        assert_eq!(Progress::Hidden.request().state.flag(), 0);
        assert_eq!(Progress::Indeterminate.request().state.flag(), 1);
        let (completed, total) = (1, 2);
        assert_eq!(
            Progress::Normal { completed, total }.request().state.flag(),
            2
        );
        assert_eq!(
            Progress::Error { completed, total }.request().state.flag(),
            4
        );
        assert_eq!(
            Progress::Paused { completed, total }.request().state.flag(),
            8
        );
    }

    #[test]
    fn only_a_bar_has_a_value() {
        assert!(!Progress::Hidden.request().has_value());
        assert!(!Progress::Indeterminate.request().has_value());
        assert!(
            Progress::Normal {
                completed: 0,
                total: 5
            }
            .request()
            .has_value()
        );
    }

    #[test]
    fn no_window_is_invalid_not_unsupported() {
        assert!(matches!(
            set_progress(0, Progress::Hidden),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(flash(0), Err(Error::Invalid(_))));
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_are_unsupported() {
        assert_eq!(
            set_progress(5, Progress::Indeterminate),
            Err(Error::Unsupported)
        );
        assert_eq!(flash(5), Err(Error::Unsupported));
    }
}
