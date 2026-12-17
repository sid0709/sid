//! Connected Apps' buttons, as the harness says what follows them (`sid_harness::connect::intend`):
//! the agent's switch turns the app's skill on or off in the profile's preferences, as Plugins &
//! MCPs does, and Sign in asks the window to open the site's own sign-in in a tab.

use sid_harness::connect::{Effect, Intent, intend};

use super::{Field, Operation, State, toggle};
use crate::services::{Action, mcp};

impl State {
    pub(in crate::pages) fn change_connect(&mut self, action: &str, field: Field<'_>) -> bool {
        let operation = match effect(action, field) {
            Some(Effect::SignIn { address, away_from }) => {
                Operation::ConnectSignIn { address, away_from }
            }
            Some(Effect::SetSkill { skill, on }) => {
                set_skill(&mut self.snapshot.preferences.agent, &skill, on);
                return true;
            }
            Some(effect) => match service(effect) {
                Some(action) => Operation::Service(action),
                None => return false,
            },
            None => return false,
        };
        self.operations.push(operation);
        true
    }
}

/// What the harness says a button of the page leads to; none for a form it does not know.
fn effect(action: &str, field: Field<'_>) -> Option<Effect> {
    let app = field("app").to_owned();
    let record = field("record").to_owned();
    let intent = match action {
        "connect-sign-in" => Intent::SignIn { app },
        "connect-agent" => Intent::Agent {
            app,
            on: toggle(field("value"))?,
        },
        "connect-app" => Intent::Connect { app },
        "connect-server" => Intent::Server {
            record,
            on: toggle(field("value"))?,
        },
        "connect-remove" => Intent::Remove { record },
        _ => return None,
    };
    intend(&intent).ok()
}

/// The service action of an effect on a server: a catalog app's server added (and signed in to, the
/// way it asks), turned on or off, or taken away.
fn service(effect: Effect) -> Option<Action> {
    Some(match effect {
        Effect::Connect { title, server, .. } => {
            Action::SaveMcp(mcp::Server::new(&title, &server, "http", "", "")?)
        }
        Effect::SetServer { record, on } => Action::SetMcpEnabled {
            id: record,
            enabled: on,
        },
        Effect::RemoveServer { record } => Action::RemoveMcp(record),
        Effect::SignIn { .. } | Effect::SetSkill { .. } => return None,
    })
}

/// A skill on or off, kept as Plugins & MCPs keeps it: one that is on until turned off is kept off
/// by its name.
fn set_skill(agent: &mut browser_core::AgentPreferences, skill: &str, on: bool) {
    agent.set_skill(skill, on, crate::sidebar::agent::on_by_default(skill));
}

#[cfg(test)]
mod tests;
