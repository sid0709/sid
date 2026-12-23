//! How much of the Mac a program may take. The person works on it meanwhile, and a program that takes
//! all of its memory or fills its disk brings the rest to a stand.

use std::{
    ffi::CString,
    mem::MaybeUninit,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

use crate::memory_size::format_bytes;

/// What a program leaves free of the disk, where so much is free when it starts.
const LEFT_FREE: u64 = 1 << 30;

pub(super) struct Room {
    /// The most memory it may have.
    pub(super) memory: u64,
    /// What it has to leave free of the disk with `folder`.
    pub(super) free: u64,
    pub(super) folder: PathBuf,
}

impl Room {
    /// Half of the Mac's memory, and all of its disk but the last gigabyte; of a disk that has less
    /// than two left, half of what is left.
    pub(super) fn on_this_mac(folder: &Path) -> Self {
        Self {
            memory: memory_of_the_mac() / 2,
            free: free_on(folder).map_or(0, |free| (free / 2).min(LEFT_FREE)),
            folder: folder.to_owned(),
        }
    }

    /// Why the process has to end, when it took more than there is for it.
    pub(super) fn overrun(&self, process: u32) -> Option<String> {
        let taken = memory_of(process).filter(|taken| *taken > self.memory);
        if let Some(taken) = taken {
            return Some(format!(
                "It was ended for the memory it took, {} of the {} this computer has for it. Work on the data in parts.",
                format_bytes(taken as i64),
                format_bytes(self.memory as i64)
            ));
        }
        free_on(&self.folder)
            .filter(|free| *free < self.free)
            .map(|free| {
                format!(
                    "It was ended for the disk it filled: {} are left on it. Write less, and remove what is not needed any more.",
                    format_bytes(free as i64)
                )
            })
    }
}

fn memory_of_the_mac() -> u64 {
    // SAFETY: the calls take a number and give one back.
    let (pages, size) = unsafe {
        (
            libc::sysconf(libc::_SC_PHYS_PAGES),
            libc::sysconf(libc::_SC_PAGESIZE),
        )
    };
    match (u64::try_from(pages), u64::try_from(size)) {
        (Ok(pages), Ok(size)) if pages * size > 0 => pages * size,
        _ => u64::MAX,
    }
}

/// The memory a process of the app's own takes, as Activity Monitor counts it.
fn memory_of(process: u32) -> Option<u64> {
    let mut usage = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: `usage` is a record of the kind that is asked for, and is written to by the call alone.
    let read = unsafe {
        libc::proc_pid_rusage(
            process as libc::c_int,
            libc::RUSAGE_INFO_V4,
            usage.as_mut_ptr().cast(),
        )
    };
    // SAFETY: it is all numbers, and was filled with zeros before.
    (read == 0).then(|| unsafe { usage.assume_init() }.ri_phys_footprint)
}

/// How much is free on the disk a folder is on.
fn free_on(folder: &Path) -> Option<u64> {
    let folder = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut about = MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: `folder` ends with a zero, and `about` is written to by the call alone.
    let read = unsafe { libc::statfs(folder.as_ptr(), about.as_mut_ptr()) };
    // SAFETY: as in `memory_of`.
    let about = (read == 0).then(|| unsafe { about.assume_init() })?;
    Some(about.f_bavail * u64::from(about.f_bsize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_told_from_one_that_takes_too_much() {
        let folder = std::env::temp_dir();
        let mac = Room::on_this_mac(&folder);
        assert!((1 << 30..1 << 45).contains(&mac.memory), "{}", mac.memory);
        assert!(mac.free <= LEFT_FREE);
        assert_eq!(mac.overrun(std::process::id()), None);
        let little = Room {
            memory: 1 << 10,
            ..Room::on_this_mac(&folder)
        };
        let why = little.overrun(std::process::id()).unwrap();
        assert!(why.starts_with("It was ended for the memory it took, "));
        assert!(why.contains(" of the 1,024 B "), "{why}");
        let full = Room {
            free: u64::MAX,
            ..Room::on_this_mac(&folder)
        };
        let why = full.overrun(std::process::id()).unwrap();
        assert!(why.starts_with("It was ended for the disk it filled: "));
        assert_eq!(memory_of(u32::MAX >> 1), None, "no such process");
        assert_eq!(free_on(Path::new("/no such folder")), None);
    }
}
