//! How many web pages this computer works on at the same time.

/// The most parts at once, on any computer: more tabs than these are not followed by anybody.
const MOST: usize = 15;
/// The fewest, however little memory there is.
const FEWEST: usize = 2;
/// What is said when the memory cannot be known.
const UNKNOWN: usize = 6;
/// The gigabytes the system, Sid itself and the person's other tabs are left with. A page gets one of the rest.
const RESERVED: u64 = 4;

/// How many parts of a task this computer carries at once, by its memory: 4 with 8 GB, 12 with 16 GB, 15 from 24 GB.
pub(in super::super) fn carried() -> usize {
    memory().map_or(UNKNOWN, carried_with)
}

fn carried_with(bytes: u64) -> usize {
    let gigabytes = (bytes >> 30).saturating_sub(RESERVED);
    usize::try_from(gigabytes)
        .unwrap_or(MOST)
        .clamp(FEWEST, MOST)
}

/// How short of memory the system says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressure {
    None,
    /// It asks its programs to free some.
    Some,
    /// It has next to none left.
    Much,
}

/// Whether one more part begins beside `working` others now. The shorter the system is of memory, the fewer are worked on at
/// once: every page would be the slower for one more.
pub(in super::super) fn has_room(working: usize) -> bool {
    working < at_once(carried(), pressure())
}

fn at_once(carried: usize, pressure: Pressure) -> usize {
    match pressure {
        Pressure::None => carried,
        Pressure::Some => (carried / 2).max(FEWEST),
        Pressure::Much => FEWEST,
    }
}

#[cfg(unix)]
fn memory() -> Option<u64> {
    // SAFETY: `sysconf` reads a number of the system's, and answers -1 when it has none.
    let (pages, size) = unsafe {
        (
            libc::sysconf(libc::_SC_PHYS_PAGES),
            libc::sysconf(libc::_SC_PAGESIZE),
        )
    };
    let (pages, size) = (u64::try_from(pages).ok()?, u64::try_from(size).ok()?);
    Some(pages.saturating_mul(size)).filter(|bytes| *bytes > 0)
}

#[cfg(not(unix))]
fn memory() -> Option<u64> {
    None
}

/// macOS tells its programs a level: 1 is normal, 2 a warning, 4 critical.
#[cfg(target_os = "macos")]
fn pressure() -> Pressure {
    let mut level: libc::c_int = 0;
    let mut size = std::mem::size_of_val(&level);
    // SAFETY: the name ends with a zero byte, and `level` is as large as `size` says.
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            (&raw mut level).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    match level {
        _ if read != 0 => Pressure::None,
        ..=1 => Pressure::None,
        2..=3 => Pressure::Some,
        _ => Pressure::Much,
    }
}

#[cfg(not(target_os = "macos"))]
fn pressure() -> Pressure {
    Pressure::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_carries_as_many_as_its_memory_has_room_for() {
        let of = |gigabytes: u64| carried_with(gigabytes << 30);
        assert_eq!([4, 8, 16, 18, 24, 64].map(of), [2, 4, 12, 14, 15, 15]);
        // This one's is known where it can be asked.
        assert_eq!(memory().is_some(), cfg!(unix));
        assert!((FEWEST..=MOST).contains(&carried()));
        // Fewer while the system is short of it, and two side by side however short it is.
        let at = |carried| {
            [Pressure::None, Pressure::Some, Pressure::Much].map(|level| at_once(carried, level))
        };
        assert_eq!([at(12), at(3)], [[12, 6, 2], [3, 2, 2]]);
        assert!(has_room(FEWEST - 1) && !has_room(MOST));
    }
}
