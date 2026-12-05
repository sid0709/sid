//! The enterprise policy an administrator deployed to this computer.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use browser_core::ManagedPolicy;

/// The policy in force, and what the Policy page says about where it came from.
#[derive(Clone, Debug, Default)]
pub(crate) struct PolicySource {
    pub(crate) policy: ManagedPolicy,
    pub(crate) note: String,
}

static CURRENT: OnceLock<ManagedPolicy> = OnceLock::new();

/// The policy in force, read once at launch.
pub(crate) fn current() -> &'static ManagedPolicy {
    CURRENT.get_or_init(ManagedPolicy::default)
}

/// Reads the policy from its platform location and puts it in force for the app and its
/// engine. A missing or unreadable file means no policy, and the Policy page says why.
pub(crate) fn load() -> PolicySource {
    let source = read_source();
    let _ = CURRENT.set(source.policy.clone());
    engine_cef::set_managed_policy(current());
    source
}

/// The address of the page that says a site is blocked.
pub(crate) fn blocked_page(address: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(address.as_bytes()).collect();
    format!("sid://settings/system/blocked?address={encoded}")
}

fn read_source() -> PolicySource {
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
