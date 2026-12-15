//! The decision model of the harness (`sid_harness::ports::Decider`) on the plan: the router's
//! questions and the checks of the screen, put to a quick model of the plan in words, and its
//! answer read as the probabilities the harness expects. The words are the harness's
//! (`sid_harness::spoken`), which a model server of the person's own is asked in too.

use std::time::Duration;

use sid_harness::{
    ports::{Decider, Decision, Error, Verdicts},
    spoken::Spoken,
};

use super::{Subscription, model::CliModel};

/// How long the router may take. A program has to start for each call, so this is longer than
/// the few seconds the router has on a key, and the run waits for it before it starts.
const ROUTE_LIMIT: Duration = Duration::from_secs(25);
/// How long a check of the screen may take.
const CHECK_LIMIT: Duration = Duration::from_secs(60);

pub(crate) struct CliDecider {
    spoken: Spoken,
}

impl CliDecider {
    /// A decision model of the plan: `id` is the settings' model for the checks, and the plan's
    /// quick model when it is blank.
    pub(crate) fn new(subscription: Subscription, id: &str) -> Self {
        Self::within(subscription, id, CHECK_LIMIT)
    }

    /// The same for the router, which is given less time.
    pub(crate) fn routing(subscription: Subscription, id: &str) -> Self {
        Self::with_model(CliModel::quick(subscription, id, "none", ROUTE_LIMIT).once_only())
    }

    fn within(subscription: Subscription, id: &str, limit: Duration) -> Self {
        Self::with_model(CliModel::quick(subscription, id, "none", limit))
    }

    fn with_model(model: CliModel) -> Self {
        Self {
            spoken: Spoken::new(Box::new(model)),
        }
    }
}

impl Decider for CliDecider {
    fn name(&self) -> &str {
        self.spoken.name()
    }

    fn decide(&self, decision: Decision) -> Result<Verdicts, Error> {
        self.spoken.decide(decision)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sid_harness::ports::{Part, Question};

    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_decision_goes_through_the_program_and_comes_back_as_verdicts() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("claude");
        fs::write(
            &program,
            "#!/bin/sh\ncat > /dev/null\nprintf '%s\\n' '{\"type\":\"result\",\"is_error\":false,\"result\":\"{\\\"answers\\\":{\\\"complete\\\":{\\\"probability\\\":0.9}}}\",\"usage\":{\"input_tokens\":3,\"output_tokens\":4}}'\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let model = CliModel::quick(Subscription::Claude, "", "none", Duration::from_secs(30))
            .with_program(&program);
        let decider = CliDecider::with_model(model);
        assert_eq!(decider.name(), "haiku");
        let verdicts = decider
            .decide(Decision {
                state: vec![Part::Text("State".into())],
                questions: BTreeMap::from([("complete".into(), Question::yes_no("Complete?"))]),
                rule: "answer_complete",
            })
            .unwrap();
        assert_eq!(verdicts.yes("complete"), Some(0.9));
        assert_eq!(verdicts.usage.output_tokens, 4);
    }
}
