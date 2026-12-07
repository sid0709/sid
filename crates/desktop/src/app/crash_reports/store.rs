//! The queue of crash reports kept on disk and the changes made to it.

use super::*;

pub(in crate::app) struct CrashStore {
    pub(super) root: PathBuf,
    pub(super) buckets: Vec<PathBuf>,
    pub(super) settings: Settings,
    pub(super) regular_only: bool,
    pub(super) asked: bool,
    pub(super) prompting: bool,
    pub(super) active: Option<Dump>,
    pub(super) retry_at: Instant,
    pub(super) failures: u32,
    pub(super) problem: Option<&'static str>,
}

impl Global for CrashStore {}

impl CrashStore {
    // Capture from a previous launch only. A process with private browsing can have that
    // content in the browser's or GPU's memory even after every private window closes.
    pub(in crate::app) fn begin(root: &Path) -> Self {
        let settings_file = root.join("crash-reports.json");
        let mut settings: Settings = fs::read(&settings_file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.check_endpoint_consent();
        let marker = root.join("crash-regular-launch");
        let previous = fs::read_to_string(&marker)
            .ok()
            .and_then(|text| text.parse::<u64>().ok());
        // A crashpad database is separate from profiles. With a custom Windows data
        // directory, its fixed AppName database may be shared by another Sid process.
        let regular_only =
            !cfg!(target_os = "windows") || std::env::var_os("SID_DATA_DIR").is_none();
        let buckets = if regular_only {
            buckets(root)
        } else {
            Vec::new()
        };
        let discovered = dumps::discover(&buckets);
        let timestamp = now();
        settings
            .queue
            .retain(|entry| discovered.contains(&entry.dump));
        for dump in discovered {
            let eligible =
                previous.is_some_and(|start| dump.time > start && dump.time <= timestamp);
            if timestamp.saturating_sub(dump.time) > RETAIN_MILLIS
                || (eligible && settings.consent == Consent::Never)
            {
                let _ = dump.delete(&buckets);
                settings.queue.retain(|entry| entry.dump != dump);
            } else if eligible {
                settings.add(dump);
            }
        }
        settings
            .queue
            .sort_unstable_by_key(|entry| std::cmp::Reverse(entry.dump.time));
        for overflow in settings
            .queue
            .drain(MAX_REPORTS.min(settings.queue.len())..)
        {
            let _ = overflow.dump.delete(&buckets);
        }
        let persisted = keep(&settings_file, &settings).is_ok();
        let _ = fs::remove_file(&marker);
        let regular_only = regular_only && fs::write(marker, timestamp.to_string()).is_ok();
        if !persisted {
            // An Always choice that could not be read or saved cannot approve current uploads.
            settings.choose(Consent::Ask);
        }
        Self {
            root: root.into(),
            buckets,
            settings,
            regular_only,
            asked: false,
            prompting: false,
            active: None,
            retry_at: Instant::now(),
            failures: 0,
            problem: None,
        }
    }

    pub(super) fn replace(&mut self, settings: Settings) -> Result<(), &'static str> {
        keep(&self.root.join("crash-reports.json"), &settings)
            .map_err(|_| "Could not save crash report settings.")?;
        self.settings = settings;
        Ok(())
    }

    pub(super) fn apply(&mut self, action: Action) -> Result<(), &'static str> {
        let mut next = self.settings.clone();
        let mut delete = Vec::new();
        match action {
            Action::Send => {
                let endpoint = next.endpoint();
                if next.consent == Consent::Never || endpoint.is_none() {
                    return Err("Set up a crash report server and allow reporting first.");
                }
                next.approved_endpoint = endpoint.map(|url| url.to_string());
                for report in &mut next.queue {
                    report.approved = true;
                }
            }
            Action::Consent(consent) => {
                if consent == Consent::Always && next.endpoint().is_none() {
                    return Err("Set up a crash report server and allow reporting first.");
                }
                next.choose(consent);
                if consent == Consent::Never {
                    delete.extend(next.queue.drain(..).map(|entry| entry.dump));
                }
            }
            Action::Discard => delete.extend(next.queue.drain(..).map(|entry| entry.dump)),
            Action::Delete(id) => next.queue.retain(|entry| {
                if entry.dump.id() == id {
                    delete.push(entry.dump.clone());
                    false
                } else {
                    true
                }
            }),
            Action::Configure { address, key } => {
                let address = if address.trim().is_empty() {
                    None
                } else {
                    Some(
                        upload::endpoint(&address)
                            .ok_or("Enter an HTTPS crash report server address.")?
                            .to_string(),
                    )
                };
                if !key.is_empty() {
                    if !upload::valid_key(&key) {
                        return Err("Enter a valid crash report ingest key.");
                    }
                    crate::private_data::set_crash_key(&self.root, &key)
                        .map_err(|_| "Could not store the crash report key securely.")?;
                }
                next.endpoint = address;
                if next.consent != Consent::Never {
                    next.choose(Consent::Ask);
                }
            }
        }
        if next.consent == Consent::Never {
            // A request already running may finish. Disabling immediately revokes every
            // queued approval, and the running request's local copy is removed on completion.
            delete.retain(|dump| self.active.as_ref() != Some(dump));
        } else if delete.iter().any(|dump| self.active.as_ref() == Some(dump)) {
            return Err("Wait for the current crash report upload to finish.");
        }
        self.replace(next)?;
        for dump in delete {
            dump.delete(&self.buckets)
                .map_err(|_| "Could not delete the local crash report.")?;
        }
        self.retry_at = Instant::now();
        self.failures = 0;
        self.problem = None;
        Ok(())
    }
}
