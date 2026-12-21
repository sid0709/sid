//! Whether other programs may control Sid, and which ones the person always allows, kept in
//! `control.json` beside the other app settings. Off until the person turns it on.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::identity::Program;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Approvals {
    /// Sid listens for other programs only when this is on.
    pub enabled: bool,
    /// Programs that connect without being asked.
    pub allowed: Vec<Allowed>,
    /// Debug mode: the programs Sid lets in may also run the agent, as if the person typed in its panel
    /// (`app/control/agent.rs`, `sid agent`). Off until the person turns it on.
    pub agent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Allowed {
    pub name: String,
    pub path: PathBuf,
    /// When the person allowed it, as YYYY-MM-DD.
    pub since: String,
}

/// Programs kept at most.
const KEPT: usize = 64;

impl Approvals {
    pub(crate) fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        let text = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, path)
    }

    pub(crate) fn allows(&self, program: &Program) -> bool {
        self.allowed.iter().any(|kept| kept.path == program.path)
    }

    /// Always allows `program`.
    pub(crate) fn allow(&mut self, program: &Program, today: String) {
        if self.allows(program) || self.allowed.len() >= KEPT {
            return;
        }
        self.allowed.push(Allowed {
            name: program.name.clone(),
            path: program.path.clone(),
            since: today,
        });
    }

    /// Takes back an approval. Returns whether there was one.
    pub(crate) fn revoke(&mut self, path: &Path) -> bool {
        let before = self.allowed.len();
        self.allowed.retain(|kept| kept.path != path);
        self.allowed.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude() -> Program {
        Program {
            name: "Claude".into(),
            path: "/Applications/Claude.app".into(),
        }
    }

    #[test]
    fn approvals_are_kept_once_and_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("control.json");
        let mut approvals = Approvals::load(&path);
        assert!(!approvals.enabled && approvals.allowed.is_empty());
        approvals.enabled = true;
        approvals.allow(&claude(), "2026-12-05".into());
        approvals.allow(&claude(), "2026-12-06".into());
        approvals.save(&path).unwrap();
        let mut read = Approvals::load(&path);
        assert_eq!(read, approvals);
        assert!(read.allows(&claude()));
        assert!(read.revoke(Path::new("/Applications/Claude.app")));
        assert!(!read.allows(&claude()));
        assert!(!read.revoke(Path::new("/Applications/Claude.app")));
    }
}
