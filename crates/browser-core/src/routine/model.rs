//! A named list of steps, what it is recorded from and imported with.

use super::*;

/// A named list of steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routine {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created: Moment,
    /// Where it begins.
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// Why a file is not a routine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not a routine of Sid's.
    NotARoutine,
    /// From a newer Sid.
    TooNew,
    /// Nothing to do.
    Empty,
}

impl Routine {
    /// A routine made from recorded steps. None when no step is left once they are made safe.
    pub fn record(
        name: &str,
        start: &str,
        steps: Vec<Step>,
        now: Moment,
        taken: &[String],
    ) -> Option<Self> {
        let mut routine = Self {
            id: fresh_id(taken, now),
            name: clip(name.trim(), 80),
            created: now,
            start: start.to_owned(),
            steps,
        };
        routine.sanitize();
        (!routine.steps.is_empty()).then_some(routine)
    }

    /// Makes the routine safe to keep: what typed into a secret field is gone, addresses are web
    /// pages, sizes are bounded. Run on what is recorded and on whatever is loaded.
    pub fn sanitize(&mut self) {
        self.name = clip(self.name.trim(), 80);
        if self.name.is_empty() {
            self.name = "Routine".into();
        }
        self.start = match crate::web_address(&self.start) {
            Some(address) if address != crate::NEW_TAB => clip(&address, 2_000),
            _ => String::new(),
        };
        self.steps.retain_mut(Step::tidy);
        self.steps.truncate(MAX_STEPS);
        self.merge_runs();
    }

    /// Typing into a field in one go is one step, and so is a run of waits.
    fn merge_runs(&mut self) {
        let mut merged: Vec<Step> = Vec::with_capacity(self.steps.len());
        for step in std::mem::take(&mut self.steps) {
            if let (Some(last), Action::Wait { ms }) = (merged.last_mut(), &step.action)
                && let Action::Wait { ms: before } = &mut last.action
            {
                *before = (*before + *ms).min(60_000);
                continue;
            }
            merged.push(step);
        }
        self.steps = merged;
    }

    /// The first step with a pause in it, from `from` on.
    pub fn next_pause(&self, from: usize) -> Option<(usize, Pause)> {
        self.steps
            .iter()
            .enumerate()
            .skip(from)
            .find_map(|(at, step)| step.pause().map(|pause| (at, pause)))
    }

    /// The routine as a file: what a person can keep or send, with no secret in it.
    pub fn export(&self) -> String {
        let mut clean = self.clone();
        clean.sanitize();
        let document = serde_json::json!({
            "sid_routine": FORMAT,
            "name": clean.name,
            "start": clean.start,
            "steps": clean.steps,
        });
        serde_json::to_string_pretty(&document).unwrap_or_default()
    }

    /// A routine from a file, checked as a stranger's.
    pub fn import(text: &str, now: Moment, taken: &[String]) -> Result<Self, ImportError> {
        if text.len() > 1_000_000 {
            return Err(ImportError::NotARoutine);
        }
        let document: serde_json::Value =
            serde_json::from_str(text).map_err(|_| ImportError::NotARoutine)?;
        let format = document["sid_routine"]
            .as_u64()
            .ok_or(ImportError::NotARoutine)?;
        if format > u64::from(FORMAT) {
            return Err(ImportError::TooNew);
        }
        let steps: Vec<Step> = lenient_steps(&document["steps"]);
        let name = document["name"].as_str().unwrap_or_default();
        let start = document["start"].as_str().unwrap_or_default();
        let mut routine = Self {
            id: fresh_id(taken, now),
            name: name.to_owned(),
            created: now,
            start: start.to_owned(),
            steps,
        };
        routine.sanitize();
        if routine.steps.is_empty() {
            return Err(ImportError::Empty);
        }
        Ok(routine)
    }
}

/// An id no routine has, made from the time.
fn fresh_id(taken: &[String], now: Moment) -> String {
    let base = format!("r{:x}", now.minutes());
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base}-{number}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(base)
}

/// The steps of a list, leaving out one that cannot be read.
fn lenient_steps(value: &serde_json::Value) -> Vec<Step> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .take(MAX_STEPS * 2)
                .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Reads a list of routines leniently, and makes each safe, as a profile loads.
pub fn lenient_routines<'de, D>(deserializer: D) -> Result<Vec<Routine>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut routines: Vec<Routine> = lenient(deserializer)?;
    for routine in &mut routines {
        routine.sanitize();
    }
    routines.retain(|routine| !routine.steps.is_empty());
    routines.truncate(MAX_ROUTINES);
    Ok(routines)
}
