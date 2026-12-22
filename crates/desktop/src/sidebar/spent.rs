//! What a run that is on has cost so far (docs/agent-sidebar.md). The harness counts every call of a model as it answers, those
//! of the parts of the task as well, and keeps the count in the run's folder. What all of a run cost it tells only at its end,
//! and of a run that was stopped never. So the panel reads the count that is kept, and asks nothing of the run.

use std::path::PathBuf;

use sid_harness::meter;

/// The count of a run's cost, read on as the run goes on.
#[derive(Default)]
pub(super) struct Spent {
    /// The run's folder, once its name is known.
    run: Option<PathBuf>,
    /// In dollars.
    cost: f64,
}

impl Spent {
    pub(super) fn cost(&self) -> f64 {
        self.cost
    }

    /// Reads what the run has cost by now. `run` says where its folder is, and is asked until it does. A count that is just
    /// being written is read the next time.
    pub(super) fn read(&mut self, run: impl FnOnce() -> Option<PathBuf>) {
        if self.run.is_none() {
            self.run = run();
        }
        if let Some(so_far) = self.run.as_deref().and_then(meter::spent) {
            self.cost = self.cost.max(so_far.cost);
        }
    }

    /// The run is over, and this is what it cost.
    pub(super) fn settle(&mut self, cost: f64) {
        *self = Self { run: None, cost };
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::{fs, path::Path};

    use sid_harness::{meter::Meter, ports::Usage};
    use tempfile::TempDir;

    use super::*;

    /// A run's folder as the harness keeps one, with what the run has come to.
    pub(in crate::sidebar) fn keep(run: &Path, cost: f64) {
        fs::create_dir_all(run).unwrap();
        Meter::kept_in(run).add(Usage {
            input_tokens: 9000,
            cost,
            ..Usage::default()
        });
    }

    fn reading(spent: &mut Spent, run: &TempDir) -> f64 {
        spent.read(|| Some(run.path().to_owned()));
        spent.cost()
    }

    #[test]
    fn a_run_has_cost_what_the_harness_counts_with_each_call() {
        let run = tempfile::tempdir().unwrap();
        let mut spent = Spent::default();
        // Its name is not known yet, and then no call has answered.
        spent.read(|| None);
        assert_eq!(spent.cost(), 0.);
        assert_eq!(reading(&mut spent, &run), 0.);
        keep(run.path(), 0.002);
        assert_eq!(reading(&mut spent, &run), 0.002);
        assert_eq!(reading(&mut spent, &run), 0.002, "no call since");
        keep(run.path(), 0.009);
        spent.read(|| panic!("the run's folder is asked for once"));
        assert_eq!(spent.cost(), 0.009);
    }

    #[test]
    fn a_count_that_is_half_written_is_waited_for() {
        let run = tempfile::tempdir().unwrap();
        let mut spent = Spent::default();
        keep(run.path(), 0.002);
        assert_eq!(reading(&mut spent, &run), 0.002);
        let kept = fs::read_dir(run.path()).unwrap().next().unwrap().unwrap();
        let whole = fs::read(kept.path()).unwrap();
        fs::write(kept.path(), &whole[..whole.len() / 2]).unwrap();
        assert_eq!(reading(&mut spent, &run), 0.002);
        keep(run.path(), 0.004);
        assert_eq!(reading(&mut spent, &run), 0.004);
    }

    #[test]
    fn what_was_spent_does_not_become_less_and_the_end_has_the_last_word() {
        let run = tempfile::tempdir().unwrap();
        let mut spent = Spent::default();
        keep(run.path(), 0.004);
        assert_eq!(reading(&mut spent, &run), 0.004);
        keep(run.path(), 0.003);
        assert_eq!(reading(&mut spent, &run), 0.004);
        spent.settle(0.006);
        assert_eq!(spent.cost(), 0.006);
    }
}
