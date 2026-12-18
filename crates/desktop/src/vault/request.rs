//! What Memory Vault drawn in GPUI asks of the vault.

pub(crate) enum Request {
    /// The page was opened, or asks to be told the vault again.
    Shown,
    AddNote {
        name: String,
        text: String,
        private: bool,
    },
    /// `text` is nothing to keep a private note's value as it is.
    UpdateNote {
        id: String,
        name: String,
        text: Option<String>,
    },
    Memo {
        id: String,
        memo: String,
    },
    Star(String),
    Lock(String),
    AnalyzeAll,
    AnalyzeAgain(String),
    Open(String),
    Reveal(String),
    Remove(String),
    RemoveFolder(String),
    Choose {
        folders: bool,
    },
    CopyProfile(u64),
    ConfirmImport,
    CancelImport,
    ConfirmAnalyze,
    CancelAnalyze,
    Stop,
    DismissReport,
    DismissNotice,
}
