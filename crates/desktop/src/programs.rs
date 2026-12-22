//! Programs the agent writes, run on this Mac with a Python that is there. What a program does may
//! come from a page's words, so it runs closed in (`closed.sb`): it reads the system's libraries, its
//! Python with that one's packages and the folder it was given, writes in that folder and in one that
//! goes with it, and reaches nothing else, neither the person's files nor the network nor another
//! program.
//!
//! Only a Mac runs programs for now. On Linux bubblewrap closes a program in just as well (all of it
//! unshared, the same folders bound into it); nobody has built that yet.

#[cfg(target_os = "macos")]
mod closed;
#[cfg(target_os = "macos")]
mod find;
#[cfg(target_os = "macos")]
mod known;
#[cfg(target_os = "macos")]
mod opened;
#[cfg(target_os = "macos")]
mod output;
#[cfg(target_os = "macos")]
mod places;
#[cfg(target_os = "macos")]
mod python;
#[cfg(target_os = "macos")]
mod room;
#[cfg(target_os = "macos")]
mod running;

use sid_harness::work::{Program, Ran};

/// What programs run with here, as a run is told of it: the Python's version and its packages. None
/// when no Python here can run them. The first call has one looked for, which takes a second or so. On
/// the window's thread nothing is waited for: a call there when the window starts has the answer
/// ready by the time a run asks.
#[cfg(target_os = "macos")]
pub(crate) fn offers() -> Option<String> {
    known::python().map(|python| python.told())
}

/// Runs a program in its folder, until it ends, its time is over or the run is stopped. Not for the
/// window's thread: it waits for the program.
#[cfg(target_os = "macos")]
pub(crate) fn run(program: &Program<'_>) -> Result<Ran, String> {
    let python = known::python().ok_or("No Python on this Mac can run programs.")?;
    closed::run(&python, program)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn offers() -> Option<String> {
    None
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn run(_: &Program<'_>) -> Result<Ran, String> {
    Err("This device cannot do that.".into())
}
