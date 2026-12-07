//! Whether the program of a plan is there and signed in, asked of the program itself.

use std::{env, time::Duration};

use super::{
    Subscription, claude, codex, find,
    process::{self, Call},
};

/// How the program is signed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Login {
    /// With the person's plan, and the plan's name when the program says it.
    Plan(Option<String>),
    /// With an API key, which bills that key and not a plan.
    Key,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not asked yet, or being asked.
    Checking,
    /// The program is not on this computer.
    Missing,
    /// The program is there and the person has not signed in.
    SignedOut,
    Ready(Login),
    /// The program is there and could not say.
    Failed(String),
}

/// Asks the program. It starts a program and waits for it: call it off the window's thread.
pub(crate) fn probe(subscription: Subscription) -> Status {
    let Some(program) = find::find(subscription) else {
        return Status::Missing;
    };
    let args = match subscription {
        Subscription::Claude => claude::status_arguments(),
        Subscription::ChatGpt => codex::status_arguments(),
    };
    let done = process::run(Call {
        program: &program,
        args,
        input: Vec::new(),
        folder: &env::temp_dir(),
        unset: subscription.keys(),
        timeout: Duration::from_secs(20),
    });
    match (done, subscription) {
        (Ok(done), Subscription::Claude) => claude::login(&done),
        (Ok(done), Subscription::ChatGpt) => codex::login(&done),
        (Err(trouble), _) => Status::Failed(trouble.to_string()),
    }
}
