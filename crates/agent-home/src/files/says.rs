//! What the cards of files say, for each view to say it in the person's language.

use sid_harness::work::Unfit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says<'a> {
    /// What a person calls a file of this kind, as the harness has it in English ("PDF", "web page").
    Kind(&'a str),
    /// What the buttons of a card do.
    Reveal,
    Save,
    Told(Told),
    /// What asks for files to go with the next message.
    Attach,
    /// What takes a file back that was to go with the next message.
    TakeBack,
    /// Why the file of this name does not go with it.
    Unfit(&'a str, Unfit),
}

/// What came of a press on a card, which the card says for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Saved,
    /// The file is not where it was.
    Gone,
    NotSaved,
    NotOpened,
}

/// How a view says it.
pub type Say = fn(Says<'_>) -> String;
