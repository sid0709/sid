//! One command for Sid's performance suites.
//!
//! `cargo run -p sid-bench --release` builds the current desktop app, then runs each
//! suite in its own folder against that app. Pass a suite name to run only that one.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

mod browser;
mod cdp;
mod debug_log;
mod display;
mod report;
mod startup;

#[path = "../jetstream/mod.rs"]
mod jetstream;
#[path = "../motionmark/mod.rs"]
mod motionmark;
#[path = "../speedometer/mod.rs"]
mod speedometer;
#[path = "../startup-cold/mod.rs"]
mod startup_cold;
#[path = "../startup-warm/mod.rs"]
mod startup_warm;

struct Suite {
    name: &'static str,
    run: fn(&Context) -> Outcome,
}

const SUITES: &[Suite] = &[
    Suite {
        name: "startup-cold",
        run: startup_cold::run,
    },
    Suite {
        name: "startup-warm",
        run: startup_warm::run,
    },
    Suite {
        name: "speedometer",
        run: speedometer::run,
    },
    Suite {
        name: "motionmark",
        run: motionmark::run,
    },
    Suite {
        name: "jetstream",
        run: jetstream::run,
    },
];

pub struct Context {
    binary: PathBuf,
    refresh_hz: Option<u32>,
    output: PathBuf,
}

pub struct Outcome {
    name: &'static str,
    ok: bool,
    summary: String,
    details: Value,
}

impl Outcome {
    fn passed(name: &'static str, summary: impl Into<String>, details: Value) -> Self {
        Self {
            name,
            ok: true,
            summary: summary.into(),
            details,
        }
    }

    fn failed(name: &'static str, summary: impl Into<String>, details: Value) -> Self {
        Self {
            name,
            ok: false,
            summary: summary.into(),
            details,
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "ok": self.ok,
            "summary": self.summary,
            "details": self.details,
        })
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("sid-bench: {error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let args = Arguments::parse(env::args().skip(1))?;
    let chosen = selected(&args.names)?;
    let root = workspace_root();
    if args.build {
        eprintln!("sid-bench: building the current Sid app");
        let status = Command::new("python3")
            .arg(root.join("packaging/build.py"))
            .current_dir(&root)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("the Sid app build failed"));
        }
    }
    let binary = browser_binary(&root)?;
    let refresh_hz = display::refresh_hz();
    let mut note = io::stdout().lock();
    display::write_hz(&mut note, refresh_hz);
    drop(note);
    let output = root.join("target/sid-bench");
    fs::create_dir_all(&output)?;
    let context = Context {
        binary: binary.clone(),
        refresh_hz,
        output: output.clone(),
    };
    let mut suites = Vec::new();
    for suite in chosen {
        let mut outcome = (suite.run)(&context);
        outcome.details = report::with_refresh(refresh_hz, outcome.details);
        let failed = !outcome.ok;
        suites.push(outcome);
        if failed && args.stop {
            break;
        }
    }
    report::write(&output, &binary, refresh_hz, &suites)?;
    if suites.iter().any(|suite| !suite.ok) {
        return Err(io::Error::other("one or more suites failed"));
    }
    Ok(())
}

struct Arguments {
    build: bool,
    stop: bool,
    names: Vec<String>,
}

impl Arguments {
    fn parse(args: impl IntoIterator<Item = String>) -> io::Result<Self> {
        let mut parsed = Self {
            build: true,
            stop: false,
            names: Vec::new(),
        };
        for arg in args {
            match arg.as_str() {
                "--help" | "-h" => {
                    print_help();
                    std::process::exit(0);
                }
                "--list" => {
                    for suite in SUITES {
                        println!("{}", suite.name);
                    }
                    std::process::exit(0);
                }
                "--no-build" => parsed.build = false,
                "--stop" => parsed.stop = true,
                name if name.starts_with('-') => {
                    return Err(io::Error::other(format!("unknown argument: {name}")));
                }
                name => parsed.names.push(name.to_owned()),
            }
        }
        Ok(parsed)
    }
}

fn selected(names: &[String]) -> io::Result<Vec<&'static Suite>> {
    if let Some(unknown) = names
        .iter()
        .find(|name| SUITES.iter().all(|suite| suite.name != *name))
    {
        return Err(io::Error::other(format!(
            "unknown suite: {unknown}. Use --list to see the suite names."
        )));
    }
    if names.is_empty() {
        return Ok(SUITES.iter().collect());
    }
    Ok(SUITES
        .iter()
        .filter(|suite| names.iter().any(|name| name == suite.name))
        .collect())
}

fn print_help() {
    println!(
        "\
sid-bench runs the current Sid app through the industry suites.

Usage:
  cargo run -p sid-bench --release
  cargo run -p sid-bench --release -- startup-cold speedometer
  cargo run -p sid-bench --release -- --no-build motionmark

Suites, in order: startup-cold, startup-warm, speedometer, motionmark, jetstream.
--no-build reuses the Sid app already in target/.
--stop skips the remaining suites after one failure.
Each suite records the display refresh rate next to its result.
Results are written to target/sid-bench/report.json.
"
    );
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
}

fn browser_binary(root: &Path) -> io::Result<PathBuf> {
    let path = if cfg!(target_os = "macos") {
        root.join("target/SID.app/Contents/MacOS/sid")
    } else if cfg!(target_os = "windows") {
        root.join("target/SID-windows/SID.exe")
    } else {
        root.join("target/SID-linux/sid")
    };
    if path.is_file() {
        Ok(path)
    } else {
        Err(io::Error::other(format!(
            "Sid is not packaged at {}. Run without --no-build so the current app is built.",
            path.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_suite_is_rejected() {
        let names = vec!["nope".to_owned()];
        assert!(selected(&names).is_err());
    }

    #[test]
    fn named_suites_keep_the_suite_order() {
        let names = vec!["jetstream".to_owned(), "startup-cold".to_owned()];
        let picked = selected(&names).unwrap();
        assert_eq!(
            picked.iter().map(|suite| suite.name).collect::<Vec<_>>(),
            ["startup-cold", "jetstream"]
        );
    }
}
