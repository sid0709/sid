//! Becoming the default browser on Linux: the desktop file and its icons in the person's own
//! data folder, then `xdg-settings` and `xdg-mime` choosing it. Packages (deb, rpm, Flatpak)
//! install the same desktop file system-wide; this runs for an unpacked tarball or an AppImage.

use std::path::Path;

use crate::{DESKTOP_ID, Result};

/// What Sid is for, as the scheme handlers and file types that make a browser the default.
const MIME_TYPES: [&str; 4] = [
    "text/html",
    "application/xhtml+xml",
    "x-scheme-handler/http",
    "x-scheme-handler/https",
];

/// A PNG of the application icon at one size (the width and height in pixels).
pub struct IconFile<'a> {
    pub size: u32,
    pub png: &'a [u8],
}

/// The text of the desktop file for the `sid` program at `exec`, whose icon is `icon` (a theme
/// name such as `org.sid.browser`, or the absolute path of an image).
///
/// The `Exec` lines quote the program's path as the Desktop Entry specification asks: in double
/// quotes, with the double quote, backtick, dollar sign and backslash escaped, and each
/// backslash written twice more because the file's own string escapes apply first; `%` is
/// written `%%` so that it is not read as a field code.
pub fn desktop_entry(exec: &Path, icon: &str) -> String {
    let exec = exec.to_string_lossy();
    let program = quote_exec(&exec);
    let try_exec = escape_string(&exec);
    let icon = escape_string(icon);
    let mime = format!("{};", MIME_TYPES.join(";"));
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.5\n\
Name=Sid\n\
GenericName=Web Browser\n\
GenericName[ko]=웹 브라우저\n\
Comment=Browse the web with Sid\n\
Comment[ko]=Sid로 웹을 탐색합니다\n\
Exec={program} %U\n\
TryExec={try_exec}\n\
Icon={icon}\n\
Terminal=false\n\
Categories=Network;WebBrowser;\n\
MimeType={mime}\n\
StartupWMClass={app_id}\n\
StartupNotify=true\n\
Actions=new-window;new-private-window;\n\
\n\
[Desktop Action new-window]\n\
Name=New Window\n\
Name[ko]=새 창\n\
Exec={program} --new-window\n\
\n\
[Desktop Action new-private-window]\n\
Name=New Private Window\n\
Name[ko]=새 시크릿 창\n\
Exec={program} --new-private-window\n",
        app_id = crate::APP_ID,
    )
}

/// One `Exec` argument, quoted for the Desktop Entry specification and the file's string escapes.
fn quote_exec(argument: &str) -> String {
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    for character in argument.chars() {
        match character {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' => quoted.push_str("\\\\\""),
            '`' => quoted.push_str("\\\\`"),
            '$' => quoted.push_str("\\\\$"),
            '%' => quoted.push_str("%%"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// A value of the desktop file's `string` type: backslash and line breaks are escaped.
fn escape_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// Whether the answer of `xdg-settings get default-web-browser` or
/// `xdg-mime query default <scheme>` names Sid's desktop file.
fn names_sid(answer: &str) -> bool {
    answer.trim() == DESKTOP_ID
}

/// Writes Sid's desktop file and icons into the person's data folder, then makes Sid the default
/// browser with `xdg-settings` (and the web types with `xdg-mime`). `exe` is the absolute path
/// of the running `sid`; when Sid runs from an AppImage (`$APPIMAGE` names an existing file) the
/// desktop file starts that file instead, because the running program lives in a temporary
/// mount. The files stay written when a tool is missing: the error says which.
///
/// Inside Flatpak this does nothing and returns [`Error::Sandboxed`]: the sandbox cannot change
/// the host's defaults, and the person chooses Sid in the desktop's settings instead.
pub fn register(exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
    imp::register(exe, icons)
}

/// Whether Sid is the default web browser: `xdg-settings get default-web-browser` names Sid's
/// desktop file, or, when that tool cannot answer, `xdg-mime query default
/// x-scheme-handler/https` does. [`Error::Unavailable`] when neither tool is installed.
pub fn is_default() -> Result<bool> {
    imp::is_default()
}

#[cfg(unix)]
mod imp;

#[cfg(not(unix))]
mod imp {
    use super::{IconFile, Path, Result};
    use crate::Error;

    pub(super) fn register(_exe: &Path, _icons: &[IconFile<'_>]) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn is_default() -> Result<bool> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests;
