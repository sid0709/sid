//! The system a report was made on: Sid's and Chromium's versions, the operating system, the
//! computer's model and memory, and Sid's engine settings (`engine.json`: switches, no names).

use std::{fs, path::Path, process::Command};

/// One line each. Runs commands, so it is called on a thread of the background.
pub(super) fn describe(root: &Path) -> Vec<String> {
    let mut lines = vec![format!("Sid {}", env!("CARGO_PKG_VERSION"))];
    // Chromium writes its version as the target of this link: `158.0.8127.108:1`.
    if let Ok(running) = fs::read_link(root.join("chromium").join("RunningChromeVersion")) {
        lines.push(format!("Chromium {}", running.to_string_lossy()));
    }
    if cfg!(target_os = "macos") {
        lines.extend(output("/usr/bin/sw_vers", &[]));
        for (name, key) in [
            ("model", "hw.model"),
            ("processor", "machdep.cpu.brand_string"),
            ("memory bytes", "hw.memsize"),
        ] {
            if let Some(value) = output("/usr/sbin/sysctl", &["-n", key]).first() {
                lines.push(format!("{name}: {value}"));
            }
        }
    } else {
        lines.push(format!(
            "{} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    }
    if let Ok(settings) = fs::read_to_string(root.join("engine.json")) {
        lines.push(format!("engine settings: {}", settings.trim()));
    }
    lines
}

/// What `program` printed, one trimmed line each; nothing when it could not run.
fn output(program: &str, args: &[&str]) -> Vec<String> {
    let Ok(output) = Command::new(program).args(args).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}
