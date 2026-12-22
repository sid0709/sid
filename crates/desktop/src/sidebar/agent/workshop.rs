//! What this computer does with the files of a chat for the harness's tools (`sid_harness::work::Workshop`): it runs the
//! programs the agent writes. The work is done on the run's thread.

use sid_harness::work::{Offers, Program, Ran, Workshop};

use crate::programs;

/// The workshop of a run.
pub(super) struct Desk;

impl Workshop for Desk {
    fn offers(&self) -> Offers {
        Offers {
            python: programs::offers(),
            ..Offers::default()
        }
    }

    fn run(&self, program: &Program<'_>) -> Result<Ran, String> {
        programs::run(program)
    }
}

/// Has what a run will ask for looked for already, so that the first one does not wait for it. It is for the window's thread,
/// which is not held up by it.
pub(super) fn get_ready() {
    programs::offers();
}

#[cfg(all(test, target_os = "macos"))]
mod tests;
