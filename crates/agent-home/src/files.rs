//! The files of a chat as both desktop views draw them (docs/agent-sidebar.md): what a run made is a card with what can
//! be done with it, and what the person hands over is a smaller one beside others. Each view says the cards' words in
//! the person's language (`Says`) and does what a press asks; how a file looks is decided here.

mod card;
mod look;
mod mark;
mod name;
mod pasted;
mod says;
mod size;
mod small;
#[cfg(test)]
mod tests;
mod tray;

pub use card::{FileCard, Press, file_card};
pub use look::is_shown;
pub(crate) use look::sizes;
pub use says::{Say, Says, Told};
pub use small::small_card;
pub use tray::{Seen, Tray, tray};
