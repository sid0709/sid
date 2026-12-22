//! What this computer does with the files of a chat for the harness's tools (`sid_harness::work::Workshop`): it opens
//! documents, draws their pages, writes other kinds and runs the programs the agent writes. The work is done on the run's
//! thread.

#[cfg(target_os = "macos")]
mod canvas;
#[cfg(target_os = "macos")]
mod documents;
#[cfg(target_os = "macos")]
mod layout;
#[cfg(target_os = "macos")]
mod letters;
#[cfg(target_os = "macos")]
mod pdf;
#[cfg(target_os = "macos")]
mod picture;
#[cfg(target_os = "macos")]
mod print;
#[cfg(target_os = "macos")]
mod tool;

#[cfg(target_os = "macos")]
use std::path::Path;
use std::sync::{Arc, atomic::AtomicBool, mpsc::Sender};

#[cfg(target_os = "macos")]
use sid_harness::work::Document;
use sid_harness::work::{Offers, Program, Ran, Workshop};

use super::Event;
use crate::programs;

/// The workshop of one run: what tells it that the run is stopped, and where the window is asked to print.
#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "only a Mac opens documents and prints pages")
)]
pub(super) struct Desk {
    pub(super) stopped: Arc<AtomicBool>,
    pub(super) events: Sender<Event>,
}

impl Workshop for Desk {
    fn offers(&self) -> Offers {
        Offers {
            #[cfg(target_os = "macos")]
            reads: true,
            #[cfg(target_os = "macos")]
            draws: true,
            // The pages of the other platforms are windowless, and Chromium prints none of those.
            #[cfg(target_os = "macos")]
            prints: true,
            #[cfg(target_os = "macos")]
            writes: documents::WRITTEN.map(str::to_owned).to_vec(),
            python: programs::offers(),
            ..Offers::default()
        }
    }

    #[cfg(target_os = "macos")]
    fn read(&self, document: &Path) -> Result<Document, String> {
        documents::read(document, &self.stopped)
    }

    #[cfg(target_os = "macos")]
    fn draw(&self, file: &Path, page: usize) -> Result<Vec<u8>, String> {
        documents::draw(file, page, &self.stopped)
    }

    #[cfg(target_os = "macos")]
    fn print(&self, page: &Path, pdf: &Path) -> Result<Vec<String>, String> {
        print::print(page, pdf, &self.events, &self.stopped)
    }

    #[cfg(target_os = "macos")]
    fn rewrite(&self, from: &Path, to: &Path) -> Result<(), String> {
        documents::rewrite(from, to, &self.stopped)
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
