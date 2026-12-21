//! The main thread's stack, read from another thread: what the main thread was doing when it stopped
//! answering (`watchdog.rs`). The thread is held for a moment (`thread_suspend`), its registers are
//! read and its frame records followed up its own stack into an array, and it is let go before
//! anything is allocated or locked, so a lock the main thread holds cannot stop the reader. The
//! addresses are named afterwards with `dladdr`: Sid's own frames by their Rust names, Chromium's by
//! the framework and the offset in it (CEF ships without its symbols; docs/diagnostics.md says how
//! to name them with the framework that has them).
//!
//! Apple silicon only: on an Intel Mac `read` answers nothing.

use std::{
    ffi::{CStr, c_char, c_int, c_void},
    sync::OnceLock,
};

type MachPort = u32;
type KernReturn = c_int;

/// `ARM_THREAD_STATE64`, and its size in the 32-bit words `thread_get_state` counts.
const ARM_THREAD_STATE64: c_int = 6;
const STATE_WORDS: u32 = 68;
/// The frames read at most.
pub(crate) const DEPTH: usize = 64;
/// A return address that arm64e code saved carries a signature in its high bits.
const ADDRESS_BITS: u64 = 0x0000_7fff_ffff_ffff;

unsafe extern "C" {
    fn mach_thread_self() -> MachPort;
    fn thread_suspend(thread: MachPort) -> KernReturn;
    fn thread_resume(thread: MachPort) -> KernReturn;
    fn thread_get_state(
        thread: MachPort,
        flavor: c_int,
        state: *mut u32,
        count: *mut u32,
    ) -> KernReturn;
    fn pthread_self() -> *mut c_void;
    fn pthread_get_stackaddr_np(thread: *mut c_void) -> *mut c_void;
    fn pthread_get_stacksize_np(thread: *mut c_void) -> usize;
    fn dladdr(address: *const c_void, info: *mut Symbol) -> c_int;
}

/// `Dl_info`.
#[repr(C)]
struct Symbol {
    file: *const c_char,
    base: *mut c_void,
    name: *const c_char,
    address: *mut c_void,
}

/// A thread whose stack can be read: its port, and where its stack lies.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thread {
    port: MachPort,
    low: u64,
    high: u64,
}

impl Thread {
    /// The thread that calls it.
    pub(crate) fn current() -> Self {
        // SAFETY: Questions about the calling thread; the port is kept for the process's life.
        unsafe {
            let me = pthread_self();
            let high = pthread_get_stackaddr_np(me) as u64;
            let size = pthread_get_stacksize_np(me) as u64;
            Self {
                port: mach_thread_self(),
                low: high.saturating_sub(size),
                high,
            }
        }
    }
}

static MAIN: OnceLock<Thread> = OnceLock::new();

/// Remembers the main thread. Called on it, as the log opens.
pub(crate) fn remember_main() {
    MAIN.get_or_init(Thread::current);
}

/// The main thread's stack now, innermost frame first, one line each; `None` when it cannot be read.
pub(crate) fn main_thread() -> Option<Vec<String>> {
    let (frames, count) = read(MAIN.get()?)?;
    Some(
        frames[..count]
            .iter()
            .enumerate()
            .map(|(index, address)| name(*address, index > 0))
            .collect(),
    )
}

/// Holds `thread`, copies its return addresses, lets it go. Nothing is allocated or locked while it
/// is held, and every address read lies on its own stack.
#[cfg(target_arch = "aarch64")]
pub(crate) fn read(thread: &Thread) -> Option<([u64; DEPTH], usize)> {
    let mut frames = [0u64; DEPTH];
    let mut count = 0;
    // `arm_thread_state64_t`: x0-x28, fp, lr, sp, pc, cpsr and padding: 34 words of 64 bits.
    let mut state = [0u64; 34];
    let mut words = STATE_WORDS;
    // SAFETY: The thread is held between suspend and resume; its registers are copied into the
    // array above, and its frame records are read only inside its stack, which a held thread
    // cannot change.
    unsafe {
        if thread_suspend(thread.port) != 0 {
            return None;
        }
        let got = thread_get_state(
            thread.port,
            ARM_THREAD_STATE64,
            state.as_mut_ptr().cast(),
            &mut words,
        );
        if got == 0 {
            let (mut fp, lr, sp, pc) = (state[29], state[30], state[31], state[32]);
            frames[0] = pc & ADDRESS_BITS;
            count = 1;
            let low = thread.low.max(sp);
            let inside = |at: u64| at >= low && at.is_multiple_of(8) && at + 16 <= thread.high;
            // A function that saves no frame record of its own (a system call's stub) has its
            // caller only in the link register.
            if inside(fp) {
                let first = std::ptr::read_volatile((fp + 8) as *const u64) & ADDRESS_BITS;
                if lr & ADDRESS_BITS != first && lr & ADDRESS_BITS != 0 {
                    frames[count] = lr & ADDRESS_BITS;
                    count += 1;
                }
            }
            while count < DEPTH && inside(fp) {
                let next = std::ptr::read_volatile(fp as *const u64);
                let back = std::ptr::read_volatile((fp + 8) as *const u64) & ADDRESS_BITS;
                if back == 0 {
                    break;
                }
                frames[count] = back;
                count += 1;
                if next <= fp {
                    break;
                }
                fp = next;
            }
        }
        thread_resume(thread.port);
        (got == 0).then_some((frames, count))
    }
}

#[cfg(not(target_arch = "aarch64"))]
pub(crate) fn read(_: &Thread) -> Option<([u64; DEPTH], usize)> {
    None
}

/// `SID+0x8492c0 sid_app::app::run+0x1140`. A return address is named by the call before it.
pub(crate) fn name(address: u64, returns: bool) -> String {
    let looked_up = if returns {
        address.saturating_sub(1)
    } else {
        address
    };
    let mut symbol = Symbol {
        file: std::ptr::null(),
        base: std::ptr::null_mut(),
        name: std::ptr::null(),
        address: std::ptr::null_mut(),
    };
    // SAFETY: `dladdr` fills the record with pointers into the loaded images' own tables.
    let found = unsafe { dladdr(looked_up as *const c_void, &mut symbol) } != 0;
    if !found || symbol.base.is_null() {
        return format!("{address:#x}");
    }
    // SAFETY: The strings are the image's path and symbol name, valid while the image is loaded.
    let (file, name) = unsafe {
        let file = (!symbol.file.is_null()).then(|| CStr::from_ptr(symbol.file).to_string_lossy());
        let name = (!symbol.name.is_null()).then(|| CStr::from_ptr(symbol.name).to_string_lossy());
        (file, name)
    };
    let image = file
        .as_deref()
        .and_then(|path| path.rsplit('/').next())
        .unwrap_or("?");
    let offset = address.saturating_sub(symbol.base as u64);
    match name {
        Some(name) => {
            let delta = address.saturating_sub(symbol.address as u64);
            let name = match rustc_demangle::try_demangle(&name) {
                Ok(rust) => format!("{rust:#}"),
                Err(_) => name.into_owned(),
            };
            format!("{image}+{offset:#x} {name}+{delta:#x}")
        }
        None => format!("{image}+{offset:#x}"),
    }
}

#[cfg(all(test, target_arch = "aarch64"))]
mod tests {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };

    use super::{Thread, name, read};

    #[inline(never)]
    fn waits_here(stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_waiting_threads_stack_shows_where_it_waits() {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, receive) = mpsc::channel();
        let waiting = {
            let stop = stop.clone();
            thread::spawn(move || {
                send.send(Thread::current()).unwrap();
                waits_here(&stop);
            })
        };
        let target = receive.recv().unwrap();
        thread::sleep(Duration::from_millis(30));
        let (frames, count) = read(&target).expect("the thread's stack");
        stop.store(true, Ordering::Relaxed);
        waiting.join().unwrap();
        let names: Vec<String> = frames[..count]
            .iter()
            .enumerate()
            .map(|(index, address)| name(*address, index > 0))
            .collect();
        assert!(
            names.iter().any(|frame| frame.contains("waits_here")),
            "{names:#?}"
        );
        assert!(count >= 3, "{names:#?}");
    }
}
