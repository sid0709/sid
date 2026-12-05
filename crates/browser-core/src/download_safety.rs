//! Downloads Sid asks about before keeping them: files that run as programs when opened, and
//! files that came over plain HTTP, which anyone on the way could have changed.

use std::path::Path;

/// Why a download is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadWarning {
    /// A program, installer, script or disk image.
    Dangerous,
    /// Fetched over plain HTTP from another computer.
    Insecure,
}

impl DownloadWarning {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Dangerous => {
                "This type of file can run programs on your computer. Keep it only if you trust where it came from."
            }
            Self::Insecure => {
                "This file came over an insecure connection (HTTP), so it could have been changed on the way."
            }
        }
    }
}

/// Programs, installers, scripts, shortcuts and disk images on the systems Sid runs on.
const DANGEROUS: &[&str] = &[
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "msp",
    "bat",
    "cmd",
    "com",
    "scr",
    "pif",
    "cpl",
    "dll",
    "sys",
    "lnk",
    "url",
    "reg",
    "inf",
    "hta",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "ps1",
    "psm1",
    "psd1",
    "jar",
    "jnlp",
    "apk",
    "xapk",
    "app",
    "dmg",
    "pkg",
    "mpkg",
    "command",
    "tool",
    "terminal",
    "workflow",
    "scpt",
    "sh",
    "bash",
    "zsh",
    "csh",
    "ksh",
    "run",
    "bin",
    "deb",
    "rpm",
    "appimage",
    "flatpakref",
    "snap",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "xll",
    "xlam",
    "docm",
    "xlsm",
    "pptm",
];

/// Whether a download named `file_name` from `url` is asked about before it is kept.
pub fn download_warning(file_name: &str, url: &str) -> Option<DownloadWarning> {
    let dangerous = Path::new(file_name.trim())
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            DANGEROUS
                .iter()
                .any(|kind| kind.eq_ignore_ascii_case(extension))
        });
    if dangerous {
        return Some(DownloadWarning::Dangerous);
    }
    let insecure =
        url::Url::parse(url).is_ok_and(|url| url.scheme() == "http" && !on_this_computer(&url));
    insecure.then_some(DownloadWarning::Insecure)
}

fn on_this_computer(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => {
            name.eq_ignore_ascii_case("localhost") || name.ends_with(".localhost")
        }
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::{DownloadWarning, download_warning};

    #[test]
    fn programs_and_plain_http_downloads_are_asked_about() {
        let https = "https://files.example/get";
        assert_eq!(
            download_warning("setup.EXE", https),
            Some(DownloadWarning::Dangerous)
        );
        assert_eq!(
            download_warning("Installer.dmg", https),
            Some(DownloadWarning::Dangerous)
        );
        assert_eq!(download_warning("report.pdf", https), None);
        assert_eq!(download_warning("archive", https), None);
        assert_eq!(
            download_warning("report.pdf", "http://files.example/report.pdf"),
            Some(DownloadWarning::Insecure)
        );
        assert_eq!(
            download_warning("report.pdf", "http://203.0.113.9/report.pdf"),
            Some(DownloadWarning::Insecure)
        );
        assert_eq!(
            download_warning("report.pdf", "http://localhost:8080/report.pdf"),
            None
        );
        assert_eq!(
            download_warning("report.pdf", "http://127.0.0.1/report.pdf"),
            None
        );
        assert_eq!(download_warning("report.pdf", "http://[::1]/a.pdf"), None);
        assert_eq!(
            download_warning("photo.png", "blob:https://site.example/1"),
            None
        );
    }
}
