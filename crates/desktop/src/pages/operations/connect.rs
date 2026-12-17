//! Connected Apps' buttons, as the harness says what follows them (`sid_harness::connect::intend`):
//! the agent's switch turns the app's skill on or off in the profile's preferences, as Plugins &
//! MCPs does, and Sign in asks the window to open the site's own sign-in in a tab.

use sid_harness::connect::{Effect, Intent, intend};

use super::{Field, Operation, State, toggle};

impl State {
    pub(in crate::pages) fn change_connect(&mut self, action: &str, field: Field<'_>) -> bool {
        match effect(action, field) {
            Some(Effect::SignIn { address, away_from }) => {
                self.operations
                    .push(Operation::ConnectSignIn { address, away_from });
                true
            }
            Some(Effect::SetSkill { skill, on }) => {
                set_skill(&mut self.snapshot.preferences.agent, &skill, on);
                true
            }
            None => false,
        }
    }
}

/// What the harness says a button of the page leads to; none for a form it does not know.
fn effect(action: &str, field: Field<'_>) -> Option<Effect> {
    let app = field("app").to_owned();
    let intent = match action {
        "connect-sign-in" => Intent::SignIn { app },
        "connect-agent" => Intent::Agent {
            app,
            on: toggle(field("value"))?,
        },
        _ => return None,
    };
    intend(&intent).ok()
}

/// A skill on or off, kept as Plugins & MCPs keeps it: one that is on until turned off is kept off
/// by its name.
fn set_skill(agent: &mut browser_core::AgentPreferences, skill: &str, on: bool) {
    agent.set_skill(skill, on, crate::sidebar::agent::on_by_default(skill));
}

#[cfg(test)]
mod tests;
