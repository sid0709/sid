use super::*;

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) enum Ending {
    Done(String),
    Failed(String),
    Cancelled,
}

impl Ending {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Done(_) => "Done",
            Self::Failed(_) => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub(crate) fn summary(&self) -> &str {
        match self {
            Self::Done(text) | Self::Failed(text) => text,
            Self::Cancelled => "",
        }
    }

    pub(super) fn limit(&mut self) {
        if let Self::Done(text) | Self::Failed(text) = self {
            // Escaped JSON may need several bytes for a single input byte.
            text.truncate(text.floor_char_boundary(RESULT_LIMIT / 8));
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct SavedResult {
    pub(crate) ending: Ending,
    pub(crate) elapsed: u64,
}

impl SavedResult {
    pub(super) fn write(&self, directory: &Path) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.as_file_mut().flush()?;
        file.persist(directory.join(RESULT_FILE))?;
        Ok(())
    }

    pub(crate) fn read(directory: &Path) -> Option<Self> {
        let file = fs::File::open(directory.join(RESULT_FILE)).ok()?;
        serde_json::from_reader(file.take(RESULT_LIMIT as u64)).ok()
    }
}

pub(super) struct FinishedRun {
    pub(super) tab: TabId,
    pub(super) title: String,
    pub(super) trace: String,
    pub(super) result: SavedResult,
}
