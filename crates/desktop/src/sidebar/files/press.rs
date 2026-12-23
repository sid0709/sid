//! What the person does with a file of a chat, in the panel and in Full Agent alike: it opens, it is shown where it is on
//! the disk, or a copy of it goes to their downloads. What came of it is said on its card.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use agent_home::files::{Press, Told, is_shown};
use gpui::{AppContext as _, Context, Window};
use sid_harness::{mission::MadeFile, work::Handed};

use crate::window::BrowserWindow;

/// What opens a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opens {
    /// A tab of Sid's: what a browser shows by itself. A page opens as a file of its own, which can read no other file and
    /// nothing of Sid's.
    Tab,
    /// The program the person has for it.
    Program,
    /// Nothing: it is shown where it is. An archive, something that would run, and what Sid does not know.
    Nothing,
}

/// By the end of its name, which is what the system goes by.
fn opens(name: &str) -> Opens {
    let end = Path::new(name).extension().unwrap_or_default();
    match end.to_string_lossy().to_ascii_lowercase().as_str() {
        "pdf" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "bmp" | "svg" | "ico"
        | "html" | "htm" | "xhtml" | "txt" | "text" | "log" | "md" | "json" | "xml" | "js"
        | "css" => Opens::Tab,
        "docx" | "doc" | "rtf" | "odt" | "pages" | "xlsx" | "xls" | "ods" | "numbers" | "csv"
        | "tsv" | "pptx" | "ppt" | "odp" | "key" | "epub" | "ics" | "vcf" | "eml" | "heic"
        | "tif" | "tiff" | "mp3" | "m4a" | "wav" | "aiff" | "flac" | "ogg" | "mp4" | "m4v"
        | "mov" | "webm" | "avi" | "mkv" => Opens::Program,
        _ => Opens::Nothing,
    }
}

impl BrowserWindow {
    /// Does what the person pressed on the card of `file`, a file of the chat numbered `chat`.
    pub(in crate::sidebar) fn press_file(
        &mut self,
        chat: u64,
        file: &MadeFile,
        press: Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !file.path.is_file() {
            self.say_of_file(file, Told::Gone, cx);
            return;
        }
        match press {
            Press::Open if is_shown(&file.media) => {
                let picture = Handed::File(file.path.clone());
                self.view_picture(picture, Some(file.name.clone()), chat, window, cx);
            }
            Press::Open => match opens(&file.name) {
                Opens::Tab => {
                    if !self.open_file(&file.path, chat, window, cx) {
                        self.say_of_file(file, Told::NotOpened, cx);
                    }
                }
                Opens::Program => cx.open_with_system(&file.path),
                Opens::Nothing => cx.reveal_path(&file.path),
            },
            Press::Reveal => cx.reveal_path(&file.path),
            Press::Save => self.save_copy(file.clone(), cx),
        }
    }

    fn save_copy(&mut self, file: MadeFile, cx: &mut Context<Self>) {
        let chosen = self.profile.preferences.downloads.directory.clone();
        let Some(folder) = chosen.or_else(dirs::download_dir) else {
            self.say_of_file(&file, Told::NotSaved, cx);
            return;
        };
        let (from, name) = (file.path.clone(), file.name.clone());
        // A large file takes a while.
        let saved = cx.background_spawn(async move { copy_to(&folder, &from, &name) });
        cx.spawn(async move |browser, cx| {
            let told = match saved.await {
                Ok(_) => Told::Saved,
                Err(_) => Told::NotSaved,
            };
            let _ = browser.update(cx, |browser, cx| browser.say_of_file(&file, told, cx));
        })
        .detach();
    }

    /// Says it on the file's card, in whichever view the person sees it.
    fn say_of_file(&mut self, file: &MadeFile, told: Told, cx: &mut Context<Self>) {
        self.sidebar.tell_of_file(file, told);
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| {
                home.tell_of_file(file.path.clone(), told, cx)
            });
        }
        cx.notify();
    }
}

/// Copies the file to `folder` under its name, or that with a number when a file there has it.
fn copy_to(folder: &Path, from: &Path, name: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let name = Path::new(name);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let end = name.extension().map(|end| end.to_string_lossy());
    let end = end.map(|end| format!(".{end}")).unwrap_or_default();
    let mut to = folder.join(format!("{stem}{end}"));
    let mut count = 1;
    // Made here before it is written, so that a file that comes at the same moment is not written over.
    while let Err(error) = fs::File::create_new(&to) {
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(error);
        }
        count += 1;
        to = folder.join(format!("{stem} ({count}){end}"));
    }
    match fs::copy(from, &to) {
        Ok(_) => Ok(to),
        Err(error) => {
            let _ = fs::remove_file(&to);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_by_the_end_of_its_name() {
        for name in ["CV.pdf", "page.HTML", "a.b.png", "notes.md", "data.json"] {
            assert_eq!(opens(name), Opens::Tab, "{name}");
        }
        for name in ["CV.docx", "list.csv", "talk.pptx", "call.m4a", "clip.MOV"] {
            assert_eq!(opens(name), Opens::Program, "{name}");
        }
        // Whatever could run, holds other files or is unknown is never opened for the person.
        for name in [
            "run.command",
            "run.sh",
            "tool.py",
            "setup.pkg",
            "disk.dmg",
            "Sid.app",
            "a.zip",
            "a.tar.gz",
            "a.jar",
            "link.webloc",
            "script.scpt",
            "macro.docm",
            "flow.workflow",
            "noend",
            ".pdf",
            "",
        ] {
            assert_eq!(opens(name), Opens::Nothing, "{name}");
        }
    }

    #[test]
    fn a_copy_never_takes_the_place_of_a_file_that_is_there() {
        let home = tempfile::tempdir().unwrap();
        let from = home.path().join("made.pdf");
        fs::write(&from, b"new").unwrap();
        // The folder is made when it is not there yet.
        let folder = home.path().join("Downloads");
        let names = ["report.pdf", "report (2).pdf", "report (3).pdf"];
        for name in names {
            let copy = copy_to(&folder, &from, "report.pdf").unwrap();
            assert_eq!(copy, folder.join(name));
            assert_eq!(fs::read(&copy).unwrap(), b"new");
        }
        assert_eq!(
            copy_to(&folder, &from, "README").unwrap(),
            folder.join("README")
        );
        assert_eq!(
            copy_to(&folder, &from, "README").unwrap(),
            folder.join("README (2)")
        );
        // One that cannot be copied leaves nothing behind.
        assert!(copy_to(&folder, &home.path().join("gone"), "other.pdf").is_err());
        assert!(!folder.join("other.pdf").exists());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 5);
    }
}
