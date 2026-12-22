//! What a run that is on has cost so far (docs/agent-sidebar.md). The harness counts a run's cost as it goes and keeps
//! the count with each of its steps, in the run's folder. What all of a run cost it tells only at its end, and of a run
//! that was stopped never. So the panel reads the last step that was kept, and asks nothing of the run.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// The count of a run's cost, read on as the run goes on.
#[derive(Default)]
pub(super) struct Spent {
    /// The run's folder, once its name is known.
    run: Option<PathBuf>,
    /// The folder in it that holds the steps, once there is one.
    steps: Option<PathBuf>,
    /// The number of the last step that was read.
    read: u32,
    /// In dollars.
    cost: f64,
}

/// A step as it is kept, as far as it is read here.
#[derive(Deserialize)]
struct Step {
    usage: Usage,
}

/// What the run had used by the end of the step, with all its steps before.
#[derive(Deserialize)]
struct Usage {
    cost: f64,
}

impl Spent {
    pub(super) fn cost(&self) -> f64 {
        self.cost
    }

    /// Reads what the run has cost by now. `run` says where its folder is, and is asked until it does.
    pub(super) fn read(&mut self, run: impl FnOnce() -> Option<PathBuf>) {
        if self.run.is_none() {
            self.run = run();
        }
        if self.steps.is_none() {
            self.steps = self.run.as_deref().and_then(steps_of);
        }
        let Some(steps) = &self.steps else {
            return;
        };
        let mut last = self.read;
        while step(steps, last + 1).is_file() {
            last += 1;
        }
        // The last one may be half written yet: then the one before it is the last that can be read.
        let found = (self.read + 1..=last).rev().find_map(|number| {
            let kept = fs::read(step(steps, number)).ok()?;
            let kept: Step = serde_json::from_slice(&kept).ok()?;
            Some((number, kept.usage.cost))
        });
        if let Some((number, cost)) = found {
            self.read = number;
            self.cost = self.cost.max(cost);
        }
    }

    /// The run is over, and this is what it cost.
    pub(super) fn settle(&mut self, cost: f64) {
        *self = Self {
            cost,
            ..Self::default()
        };
    }
}

/// The folder in the run's that its steps are kept in: none before the first of them.
fn steps_of(run: &Path) -> Option<PathBuf> {
    let mut inside = fs::read_dir(run).ok()?.flatten().map(|entry| entry.path());
    inside.find(|folder| step(folder, 1).is_file())
}

/// The file of step `number`, as the harness calls it.
fn step(steps: &Path, number: u32) -> PathBuf {
    steps.join(format!("{number:03}.json"))
}

#[cfg(test)]
pub(super) mod tests {
    use tempfile::TempDir;

    use super::*;

    /// A run's folder as the harness keeps one, with what the run had cost at each of its steps.
    pub(in crate::sidebar) fn keep(run: &Path, costs: &[f64]) {
        let steps = run.join("0a1b2c");
        fs::create_dir_all(&steps).unwrap();
        fs::write(run.join("task.md"), "Find a desk lamp under $80").unwrap();
        for (at, cost) in costs.iter().enumerate() {
            let usage = serde_json::json!({ "input_tokens": 9000, "cost": cost });
            let kept = serde_json::json!({ "seq": at + 1, "status": "working", "usage": usage });
            fs::write(step(&steps, at as u32 + 1), kept.to_string()).unwrap();
            fs::write(steps.join(format!("{:03}.model.json", at + 1)), "[]").unwrap();
        }
    }

    fn reading(spent: &mut Spent, run: &TempDir) -> f64 {
        spent.read(|| Some(run.path().to_owned()));
        spent.cost()
    }

    #[test]
    fn a_run_has_cost_what_its_last_step_says() {
        let run = tempfile::tempdir().unwrap();
        let mut spent = Spent::default();
        // Its name is not known yet. Then it has a folder that is not for steps, and one with none so far.
        spent.read(|| None);
        assert_eq!(spent.cost(), 0.);
        fs::create_dir(run.path().join("files")).unwrap();
        assert_eq!(reading(&mut spent, &run), 0.);
        keep(run.path(), &[]);
        assert_eq!(reading(&mut spent, &run), 0.);
        keep(run.path(), &[0.001, 0.002]);
        assert_eq!(reading(&mut spent, &run), 0.002);
        assert_eq!(reading(&mut spent, &run), 0.002, "no step since");
        // Several steps can come between two looks, and the folder is known by then.
        keep(run.path(), &[0.001, 0.002, 0.004, 0.009]);
        spent.read(|| panic!("the run's folder is asked for once"));
        assert_eq!(spent.cost(), 0.009);
    }

    #[test]
    fn a_step_that_cannot_be_read_is_waited_for_and_holds_nothing_up() {
        let run = tempfile::tempdir().unwrap();
        keep(run.path(), &[0.001, 0.002, 0.004]);
        let third = step(&run.path().join("0a1b2c"), 3);
        let whole = fs::read(&third).unwrap();
        let mut spent = Spent::default();
        fs::write(&third, &whole[..whole.len() / 2]).unwrap();
        assert_eq!(reading(&mut spent, &run), 0.002, "the one before it");
        fs::write(&third, whole).unwrap();
        assert_eq!(reading(&mut spent, &run), 0.004);
        // One that stays as it is does not keep those after it from being read.
        keep(run.path(), &[0.001, 0.002, 0.004, 0.005, 0.007]);
        fs::write(step(&run.path().join("0a1b2c"), 4), "{").unwrap();
        assert_eq!(reading(&mut spent, &run), 0.007);
    }

    #[test]
    fn what_was_spent_does_not_become_less_and_the_end_has_the_last_word() {
        let run = tempfile::tempdir().unwrap();
        let mut spent = Spent::default();
        keep(run.path(), &[0.004]);
        assert_eq!(reading(&mut spent, &run), 0.004);
        keep(run.path(), &[0.004, 0.003]);
        assert_eq!(reading(&mut spent, &run), 0.004);
        spent.settle(0.006);
        assert_eq!(spent.cost(), 0.006);
    }
}
