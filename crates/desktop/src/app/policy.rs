//! The enterprise policy an administrator deployed to this computer.

use std::{
    fs,
    path::{Path, PathBuf},
};

use browser_core::ManagedPolicy;

/// The policy in force, and what the Policy page says about where it came from.
#[derive(Clone, Debug, Default)]
pub(crate) struct PolicySource {
    pub(crate) policy: ManagedPolicy,
    pub(crate) note: String,
}

/// Reads the policy from its platform location. A missing or unreadable file means no
/// policy, and the Policy page says why.
pub(crate) fn load() -> PolicySource {
    let Some(path) = source_path() else {
        return PolicySource {
            policy: ManagedPolicy::default(),
            note: "This platform has no policy source.".into(),
        };
    };
    if !path.exists() {
        return PolicySource {
            policy: ManagedPolicy::default(),
            note: format!("No policy is deployed. Sid reads {}.", path.display()),
        };
    }
    match read(&path) {
        Ok(policy) => PolicySource {
            policy,
            note: format!("Read from {}.", path.display()),
        },
        Err(error) => {
            eprintln!(
                "Sid: could not read the policy at {}: {error}",
                path.display()
            );
            PolicySource {
                policy: ManagedPolicy::default(),
                note: format!("Could not read {}: {error}", path.display()),
            }
        }
    }
}

/// A managed preferences property list on macOS, which MDM deploys; a JSON file on Windows
/// and Linux, which Group Policy scripts and configuration management deploy.
fn source_path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(PathBuf::from(
            "/Library/Managed Preferences/com.sid.browser.plist",
        ))
    } else if cfg!(target_os = "windows") {
        std::env::var_os("ProgramData")
            .map(|dir| PathBuf::from(dir).join("Sid").join("policy.json"))
    } else {
        Some(PathBuf::from("/etc/sid/policy.json"))
    }
}

fn read(path: &Path) -> Result<ManagedPolicy, String> {
    if path
        .extension()
        .is_some_and(|extension| extension == "plist")
    {
        plist::from_file(path).map_err(|error| error.to_string())
    } else {
        let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    }
}
