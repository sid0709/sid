mod assets;
mod canvas;
mod cards;
mod chat;
mod data;
mod hero;
mod home;
mod logic;
mod missions;
mod model;
mod profile;
mod prompt;
mod theme;
mod today;
mod top_bar;

pub use assets::{list as list_assets, load as load_asset};
pub use cards::{CardChoice, CardColors, ChoiceCard, choice_card};
pub use home::{
    AgentHome, LiveQuestion, LiveQuestionKind, LiveRequest, ResourceInfo, SettingsPage, TodayAction,
};
pub use profile::ProfileBadge;
pub use prompt::install_keymap;

/// Whether the Full Agent offers its demo, whose missions and memories are samples: only when
/// Sid is started for a demo or screenshots with `SID_DEMO=1`.
pub(crate) fn demo_offered() -> bool {
    std::env::var_os("SID_DEMO").is_some_and(|value| value == "1")
}
