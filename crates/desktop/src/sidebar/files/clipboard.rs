//! The files the person copied in the system's file manager. GPUI reads words and pictures off the clipboard, and of a
//! copied file only its name.

use std::path::PathBuf;

/// The files on the clipboard, in their order; none when something else is on it.
#[cfg(target_os = "macos")]
pub(crate) fn copied_files() -> Vec<PathBuf> {
    use cocoa::base::id;
    use objc::{class, msg_send, sel, sel_impl};

    // SAFETY: AppKit's shared pasteboard, asked for on the thread the windows are drawn on.
    let clipboard: id = unsafe { msg_send![class!(NSPasteboard), generalPasteboard] };
    mac::files_on(clipboard)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn copied_files() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        ffi::{CStr, OsStr},
        os::{raw::c_char, unix::ffi::OsStrExt as _},
        path::PathBuf,
    };

    use cocoa::base::{YES, id, nil};
    use objc::{class, msg_send, sel, sel_impl};

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        /// Reads only the addresses that are files.
        static NSPasteboardURLReadingFileURLsOnlyKey: id;
    }

    pub(super) fn files_on(clipboard: id) -> Vec<PathBuf> {
        let mut files = Vec::new();
        // SAFETY: AppKit and Foundation lookups inside an autorelease pool, with the documented types: an array of
        // classes, a dictionary of options, and an array of NSURLs back. Nothing of them is used after the pool.
        unsafe {
            let pool: id = msg_send![class!(NSAutoreleasePool), new];
            let kinds: id = msg_send![class!(NSArray), arrayWithObject: class!(NSURL)];
            let yes: id = msg_send![class!(NSNumber), numberWithBool: YES];
            let options: id = msg_send![
                class!(NSDictionary),
                dictionaryWithObject: yes
                forKey: NSPasteboardURLReadingFileURLsOnlyKey
            ];
            let found: id = msg_send![clipboard, readObjectsForClasses: kinds options: options];
            let count: usize = if found == nil {
                0
            } else {
                msg_send![found, count]
            };
            for at in 0..count {
                let address: id = msg_send![found, objectAtIndex: at];
                // What Finder puts there names a file by its number: this is its path, for one that is still there.
                let address: id = msg_send![address, filePathURL];
                if address == nil {
                    continue;
                }
                let path: *const c_char = msg_send![address, fileSystemRepresentation];
                if !path.is_null() {
                    let path = OsStr::from_bytes(CStr::from_ptr(path).to_bytes());
                    files.push(PathBuf::from(path));
                }
            }
            let _: () = msg_send![pool, drain];
        }
        files
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;

    use cocoa::{
        base::{id, nil},
        foundation::NSString as _,
    };
    use objc::{class, msg_send, sel, sel_impl};

    /// What stands on a clipboard with these things on it. It is one of the test's own: the person's is left alone.
    fn found_on(things: &[id]) -> Vec<std::path::PathBuf> {
        // SAFETY: AppKit's own calls, with the types it documents, on a pasteboard that is let go of again.
        unsafe {
            let clipboard: id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
            let _: isize = msg_send![clipboard, clearContents];
            let all: id =
                msg_send![class!(NSArray), arrayWithObjects: things.as_ptr() count: things.len()];
            let _: cocoa::base::BOOL = msg_send![clipboard, writeObjects: all];
            let found = super::mac::files_on(clipboard);
            let _: () = msg_send![clipboard, releaseGlobally];
            found
        }
    }

    fn words(text: &str) -> id {
        // SAFETY: a string made from Rust's own words.
        unsafe { cocoa::foundation::NSString::alloc(nil).init_str(text) }
    }

    #[test]
    fn copied_files_are_found_by_their_paths_and_nothing_else_is() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let names = ["lamps, all of them.txt", "가격표.csv"];
        let paths = names.map(|name| home.join(name));
        let files = paths.each_ref().map(|path| {
            fs::write(path, path.file_name().unwrap().to_str().unwrap()).unwrap();
            let path = words(path.to_str().unwrap());
            // SAFETY: as above.
            let file: id = unsafe { msg_send![class!(NSURL), fileURLWithPath: path] };
            file
        });
        // The system spells a name in its own way ("한" as its three letters): it is the file that counts.
        let found = found_on(&files);
        let read: Vec<String> = found
            .iter()
            .map(|path| fs::read_to_string(path).unwrap())
            .collect();
        assert_eq!(read, names);
        // SAFETY: as above.
        let page: id =
            unsafe { msg_send![class!(NSURL), URLWithString: words("https://example.com/a.txt")] };
        assert_eq!(found_on(&[page]), Vec::<std::path::PathBuf>::new());
        assert_eq!(
            found_on(&[words(paths[0].to_str().unwrap())]),
            Vec::<std::path::PathBuf>::new()
        );
        assert_eq!(found_on(&[]), Vec::<std::path::PathBuf>::new());
    }
}
