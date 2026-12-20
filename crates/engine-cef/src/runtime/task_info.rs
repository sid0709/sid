//! What Chromium's task manager says about one task, read through CEF's C interface.
//!
//! The safe `TaskManager::task_info` of the `cef` crate cannot be used for this: it copies the
//! caller's `TaskInfo` into a struct of its own, gives that to CEF, and never copies the answer
//! back, so the caller's struct stays as it was made, with no title, no processor use, no memory
//! and nothing that can be ended. Every task read that way looks empty, whatever Chromium has
//! measured (the first test below shows it). The call is made here on the raw struct instead, and
//! what CEF wrote is copied out.

use std::{mem, ptr, slice};

use cef::{ImplTaskManager as _, TaskManager, sys};

/// The kinds of task Chromium's task manager lists, as far as Sid tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    /// Sid's own process.
    Browser,
    /// The process that draws for all the others.
    Gpu,
    /// A helper that serves the browser: the network, storage, audio and the like.
    Utility,
    /// A page, a frame of one or a tool of the page, which run in a renderer process.
    Renderer,
    /// An extension.
    Extension,
    /// A worker that a page started.
    Worker,
    /// Anything else, a kind that a later Chromium adds included.
    Other,
}

impl TaskKind {
    /// Whether the task is part of what the person has open (tabs, frames, extensions and their
    /// workers), as Chrome's task manager sorts them under "Tabs and extensions", and not one of
    /// the browser's own processes.
    pub fn in_pages(self) -> bool {
        matches!(self, Self::Renderer | Self::Extension | Self::Worker)
    }
}

/// What CEF says about a task.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Details {
    pub title: String,
    pub kind: TaskKind,
    pub can_end: bool,
    /// The share of the processors the task's process takes, 100 being one of them.
    pub cpu: f64,
    /// The task's memory footprint in bytes; 0 until Chromium has measured it.
    pub memory: i64,
}

/// Reads task `id`. None when it is not a task of the manager, or the call was not made on the
/// browser's thread.
pub(super) fn details(manager: &TaskManager, id: i64) -> Option<Details> {
    let raw = manager.get_raw();
    // SAFETY: `raw` is the task manager that `manager` keeps alive. `info` is a C struct made as
    // CEF wants it, with its size set, that CEF fills in only when it answers 1; the title it
    // makes belongs to the caller, so it is copied and then freed, once.
    unsafe {
        let get = (*raw).get_task_info?;
        let mut info: sys::_cef_task_info_t = mem::zeroed();
        info.size = mem::size_of::<sys::_cef_task_info_t>();
        if get(raw, id, &mut info) == 0 {
            return None;
        }
        let details = from_raw(&info);
        free(&mut info.title);
        Some(details)
    }
}

/// Copies what a task's struct holds, which stays the caller's to free.
fn from_raw(info: &sys::_cef_task_info_t) -> Details {
    Details {
        title: text(&info.title),
        // The number it is: a Chromium later than this build may have a kind it does not list.
        // SAFETY: the kind is a `repr(u32)` enum, so its place holds a u32 whatever it says.
        kind: kind(unsafe { ptr::addr_of!(info.type_).cast::<u32>().read() }),
        can_end: info.is_killable != 0,
        cpu: if info.cpu_usage.is_finite() {
            info.cpu_usage.max(0.)
        } else {
            0.
        },
        memory: info.memory,
    }
}

/// The kind that CEF's number stands for (`cef_task_type_t`).
fn kind(number: u32) -> TaskKind {
    match number {
        1 => TaskKind::Browser,
        2 => TaskKind::Gpu,
        // A Linux zygote, a utility process and a sandbox helper.
        3 | 4 | 9 => TaskKind::Utility,
        // A renderer, and a browser plugin guest.
        5 | 7 => TaskKind::Renderer,
        6 => TaskKind::Extension,
        // A dedicated, a shared and a service worker.
        10..=12 => TaskKind::Worker,
        _ => TaskKind::Other,
    }
}

/// The text of a CEF string, empty for a string with none.
fn text(string: &sys::cef_string_t) -> String {
    if string.str_.is_null() || string.length == 0 {
        return String::new();
    }
    // SAFETY: the string owns `length` UTF-16 units at `str_` until it is freed.
    String::from_utf16_lossy(unsafe {
        slice::from_raw_parts(string.str_.cast::<u16>(), string.length)
    })
}

/// Frees the text a CEF string owns, as `cef_string_utf16_clear` does: with the destructor the
/// string carries, which is the one of whoever made it. It is called here and not through the
/// library, so that the call needs nothing of it.
///
/// # Safety
///
/// `string` is a CEF string that nothing else owns or reads from now on.
unsafe fn free(string: &mut sys::cef_string_t) {
    if let Some(destructor) = string.dtor
        && !string.str_.is_null()
    {
        // SAFETY: the destructor is the string's own, and `str_` its text.
        unsafe { destructor(string.str_) };
    }
    *string = sys::cef_string_t {
        str_: ptr::null_mut(),
        length: 0,
        dtor: None,
    };
}

#[cfg(test)]
mod tests {
    use std::{
        os::raw::c_int,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use cef::{TaskInfo, rc::ConvertReturnValue as _};

    use super::*;

    /// A task's struct as CEF leaves it, with `title` as the text of its title: the units stay
    /// owned by the caller, so that nothing here is freed by CEF.
    fn raw(title: &mut [u16], kind: u32) -> sys::_cef_task_info_t {
        // SAFETY: the struct is plain data, for which zero is a valid, empty value.
        let mut info: sys::_cef_task_info_t = unsafe { mem::zeroed() };
        info.size = mem::size_of::<sys::_cef_task_info_t>();
        info.title = sys::cef_string_t {
            str_: title.as_mut_ptr().cast(),
            length: title.len(),
            dtor: None,
        };
        // SAFETY: as in `from_raw`.
        unsafe { ptr::addr_of_mut!(info.type_).cast::<u32>().write(kind) };
        info
    }

    #[test]
    fn a_task_reads_into_what_cef_wrote() {
        let mut title: Vec<u16> = "Tab: Hacker News".encode_utf16().collect();
        let mut info = raw(&mut title, 5);
        info.is_killable = 1;
        info.cpu_usage = 12.5;
        info.memory = 150 * 1_048_576;
        assert_eq!(
            from_raw(&info),
            Details {
                title: "Tab: Hacker News".into(),
                kind: TaskKind::Renderer,
                can_end: true,
                cpu: 12.5,
                memory: 150 * 1_048_576,
            }
        );
    }

    #[test]
    fn a_task_before_it_is_measured_reads_as_nothing_measured() {
        let mut title: Vec<u16> = Vec::new();
        let info = raw(&mut title, 1);
        let read = from_raw(&info);
        assert_eq!(read.title, "");
        assert_eq!(read.kind, TaskKind::Browser);
        assert!(!read.can_end);
        assert_eq!((read.cpu, read.memory), (0., 0));
    }

    #[test]
    fn a_processor_share_that_is_not_a_number_reads_as_none() {
        let mut title: Vec<u16> = Vec::new();
        for share in [f64::NAN, f64::INFINITY, -3.] {
            let mut info = raw(&mut title, 2);
            info.cpu_usage = share;
            assert_eq!(from_raw(&info).cpu, 0.);
        }
    }

    #[test]
    fn a_title_that_is_not_text_keeps_what_is_readable() {
        // A lone high surrogate, then text.
        let mut title = vec![0xD800, u16::from(b'a')];
        let info = raw(&mut title, 5);
        assert_eq!(from_raw(&info).title, "\u{FFFD}a");
    }

    #[test]
    fn the_kinds_follow_the_numbers_cef_gives() {
        let kinds = [
            (0, TaskKind::Other),
            (1, TaskKind::Browser),
            (2, TaskKind::Gpu),
            (3, TaskKind::Utility),
            (4, TaskKind::Utility),
            (5, TaskKind::Renderer),
            (6, TaskKind::Extension),
            (7, TaskKind::Renderer),
            (8, TaskKind::Other),
            (9, TaskKind::Utility),
            (10, TaskKind::Worker),
            (11, TaskKind::Worker),
            (12, TaskKind::Worker),
            (13, TaskKind::Other),
            (u32::MAX, TaskKind::Other),
        ];
        for (number, expected) in kinds {
            assert_eq!(kind(number), expected, "kind {number}");
        }
    }

    #[test]
    fn what_a_person_has_open_is_apart_from_the_browsers_own_processes() {
        for kind in [TaskKind::Renderer, TaskKind::Extension, TaskKind::Worker] {
            assert!(kind.in_pages(), "{kind:?}");
        }
        for kind in [
            TaskKind::Browser,
            TaskKind::Gpu,
            TaskKind::Utility,
            TaskKind::Other,
        ] {
            assert!(!kind.in_pages(), "{kind:?}");
        }
    }

    /// A task manager that answers as CEF's does: `get_task_info` turns away a struct of the wrong
    /// size and a task it does not know, and for the one it knows fills the struct in, with a
    /// title it makes and the caller must free.
    mod fake {
        use super::*;

        pub const TASK: i64 = 7;
        pub const TITLE: &str = "Tab: Hacker News";
        pub const MEMORY: i64 = 646 * 1_048_576;
        /// How many of the titles it made have been freed by the destructor given with them.
        pub static FREED: AtomicUsize = AtomicUsize::new(0);

        unsafe extern "C" fn add_ref(_: *mut sys::_cef_base_ref_counted_t) {}
        /// Not the last reference, so that nothing is freed: the manager lives as long as the test.
        unsafe extern "C" fn release(_: *mut sys::_cef_base_ref_counted_t) -> c_int {
            0
        }
        unsafe extern "C" fn yes(_: *mut sys::_cef_base_ref_counted_t) -> c_int {
            1
        }

        unsafe extern "C" fn free_title(text: *mut sys::char16_t) {
            // SAFETY: made in `get_task_info` as a boxed slice of this length.
            drop(unsafe {
                Box::from_raw(ptr::slice_from_raw_parts_mut(
                    text,
                    TITLE.encode_utf16().count(),
                ))
            });
            FREED.fetch_add(1, Ordering::SeqCst);
        }

        unsafe extern "C" fn get_task_info(
            _: *mut sys::_cef_task_manager_t,
            id: i64,
            info: *mut sys::_cef_task_info_t,
        ) -> c_int {
            // SAFETY: the caller gives a struct that stands.
            let info = unsafe { &mut *info };
            if info.size != mem::size_of::<sys::_cef_task_info_t>() || id != TASK {
                return 0;
            }
            let title: Box<[u16]> = TITLE.encode_utf16().collect();
            let length = title.len();
            info.id = id;
            info.title = sys::cef_string_t {
                str_: Box::into_raw(title).cast(),
                length,
                dtor: Some(free_title),
            };
            info.is_killable = 1;
            info.cpu_usage = 12.5;
            info.memory = MEMORY;
            // SAFETY: as in `from_raw`.
            unsafe { ptr::addr_of_mut!(info.type_).cast::<u32>().write(5) };
            1
        }

        /// The manager, left standing for as long as the test runs (it is a few bytes).
        pub fn manager() -> TaskManager {
            // SAFETY: the struct is plain data, for which zero is a valid, empty value.
            let mut raw: Box<sys::_cef_task_manager_t> = Box::new(unsafe { mem::zeroed() });
            raw.base.size = mem::size_of::<sys::_cef_task_manager_t>();
            raw.base.add_ref = Some(add_ref);
            raw.base.release = Some(release);
            raw.base.has_one_ref = Some(yes);
            raw.base.has_at_least_one_ref = Some(yes);
            raw.get_task_info = Some(get_task_info);
            Box::into_raw(raw).wrap_result()
        }
    }

    #[test]
    fn the_raw_call_gets_the_answer_the_safe_one_of_the_cef_crate_loses() {
        let manager = fake::manager();

        // The safe call says it worked, and leaves the struct as it was made. If this stops
        // being so after an update of the `cef` crate, `details` can go back to `task_info`.
        let mut info = TaskInfo::default();
        assert_ne!(manager.task_info(fake::TASK, Some(&mut info)), 0);
        assert_eq!(info.title.to_string(), "");
        assert_eq!(info.memory, 0);
        assert_eq!(info.is_killable, 0);

        // The raw one has the answer, and frees the title that was made for it, once.
        let freed = fake::FREED.load(Ordering::SeqCst);
        assert_eq!(
            details(&manager, fake::TASK),
            Some(Details {
                title: fake::TITLE.into(),
                kind: TaskKind::Renderer,
                can_end: true,
                cpu: 12.5,
                memory: fake::MEMORY,
            })
        );
        assert_eq!(fake::FREED.load(Ordering::SeqCst), freed + 1);
    }

    #[test]
    fn a_task_the_manager_does_not_know_is_none() {
        let manager = fake::manager();
        assert_eq!(details(&manager, 99), None);
        assert_eq!(details(&manager, -1), None);
    }

    #[test]
    fn freeing_a_title_leaves_an_empty_string_that_frees_nothing_twice() {
        let mut title: Vec<u16> = "x".encode_utf16().collect();
        let mut string = raw(&mut title, 0).title;
        // No destructor: the text is the caller's, and stays.
        // SAFETY: nothing else reads the string.
        unsafe { free(&mut string) };
        assert!(string.str_.is_null());
        assert_eq!(string.length, 0);
        assert!(string.dtor.is_none());
        assert_eq!(title, ["x".encode_utf16().next().unwrap()]);
        // SAFETY: as above; a freed string is empty.
        unsafe { free(&mut string) };
    }
}
