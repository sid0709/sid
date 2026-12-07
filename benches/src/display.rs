//! The display refresh rate recorded beside every suite.
//!
//! MotionMark's own target can differ from this number. Both are kept.

use std::{io::Write, process::Command};

pub fn refresh_hz() -> Option<u32> {
    platform_refresh_hz()
}

#[cfg(target_os = "macos")]
fn platform_refresh_hz() -> Option<u32> {
    macos_refresh_hz()
}

#[cfg(target_os = "linux")]
fn platform_refresh_hz() -> Option<u32> {
    linux_refresh_hz()
}

#[cfg(target_os = "windows")]
fn platform_refresh_hz() -> Option<u32> {
    windows_refresh_hz()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn platform_refresh_hz() -> Option<u32> {
    None
}

#[cfg(target_os = "macos")]
fn macos_refresh_hz() -> Option<u32> {
    let output = Command::new("swift")
        .args([
            "-e",
            "import AppKit; if let screen = NSScreen.main { print(screen.maximumFramesPerSecond) } else { print(0) }",
        ])
        .output()
        .ok()?;
    parse_hz(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(target_os = "linux")]
fn linux_refresh_hz() -> Option<u32> {
    let output = Command::new("xrandr").arg("--current").output().ok()?;
    parse_xrandr(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(target_os = "windows")]
fn windows_refresh_hz() -> Option<u32> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_VideoController | Select-Object -First 1 -ExpandProperty CurrentRefreshRate)",
        ])
        .output()
        .ok()?;
    parse_hz(&String::from_utf8_lossy(&output.stdout))
}

fn parse_hz(text: &str) -> Option<u32> {
    text.lines().rev().find_map(|line| {
        let hz: u32 = line.trim().parse().ok()?;
        (hz > 0).then_some(hz)
    })
}

#[cfg(any(test, target_os = "linux"))]
fn parse_xrandr(text: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let marked = line.split_whitespace().find(|token| token.contains('*'))?;
        let number: f64 = marked.trim_end_matches(['*', '+']).parse().ok()?;
        let hz = number.round();
        (hz > 0.0 && hz < 1000.0).then_some(hz as u32)
    })
}

pub fn write_hz(out: &mut impl Write, hz: Option<u32>) {
    match hz {
        Some(hz) => writeln!(out, "Display refresh rate: {hz} Hz").ok(),
        None => writeln!(out, "Display refresh rate: unavailable").ok(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrandr_uses_the_marked_rate() {
        let text = "\
eDP-1 connected primary 2560x1600+0+0
   2560x1600     120.00*+  60.00
HDMI-1 disconnected
";
        assert_eq!(parse_xrandr(text), Some(120));
    }

    #[test]
    fn a_zero_or_blank_rate_is_missing() {
        assert_eq!(parse_hz("0\n"), None);
        assert_eq!(parse_hz("\n"), None);
        assert_eq!(parse_hz("warning\n120\n"), Some(120));
    }
}
