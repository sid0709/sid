//! What a run does with the person's vault on the page: hands a file control the copy of a file
//! the vault keeps, types the words of a private note by its key, and takes those words out of
//! everything the model is told.

use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant},
};

use engine_cef::{FileTarget, PageRequest};
use serde_json::Value;
use sid_harness::action::{Action, Kind, Target};

use super::TabBrowser;
use crate::vault::Kit;

/// How long a click is given to open the page's file picker.
const PICKER_WAIT: Duration = Duration::from_secs(3);
/// How often the held picker is looked for meanwhile.
const PICKER_LOOK: Duration = Duration::from_millis(50);
/// How long a click is given before it is asked whether it opened a picker.
const PICKER_SETTLE: Duration = Duration::from_millis(110);
/// How long a page is given to take a file it was handed.
const ATTACHED_SETTLE: Duration = Duration::from_millis(300);

const NO_FILE: &str = "the task has no file to upload";
const DISABLED: &str = "the file control is disabled: the page does not take a file there yet";
const NO_PICKER: &str = "the click did not open a file picker";
const NO_CONTROL: &str = "the browser did not say which control asked for the file";

impl TabBrowser {
    /// The browser with what the run was handed of the vault.
    pub(in super::super) fn with_vault(mut self, kit: Kit) -> Self {
        self.kit = kit;
        self
    }

    /// Keeps the words of a detail the person gave privately, to be typed by its key.
    pub(in super::super) fn keep_secret(&self, key: &str, value: &str) {
        self.kit
            .secrets
            .set(BTreeMap::from([(key.to_owned(), value.to_owned())]));
    }

    /// Why an action that types a private detail cannot run, when the run was not handed it.
    pub(super) fn missing_detail(&self, action: &Action) -> Option<String> {
        match &action.kind {
            Kind::Type {
                vault: Some(key), ..
            } if self.kit.secrets.get(key).is_none() => Some(format!(
                "the value of the vault detail {key:?} was not handed to the runner by the app, so it was not typed"
            )),
            _ => None,
        }
    }

    /// Types the words of the private detail `key` into the field that has the focus, which may
    /// be a password box.
    pub(super) fn type_detail(&self, key: &str, state: &Value) -> Result<(), String> {
        let value = self
            .kit
            .secrets
            .get(key)
            .ok_or_else(|| "The private detail is not at hand.".to_owned())?;
        self.type_text(&value, true, state)
    }

    /// Types `text` into the field that has the focus; a secret may go into a password box.
    pub(super) fn type_text(&self, text: &str, secret: bool, state: &Value) -> Result<(), String> {
        let focused = state["editable"].as_bool() == Some(true)
            || secret && state["secretField"].as_bool() == Some(true);
        if !focused {
            return Err("No editable field has focus.".into());
        }
        self.page(PageRequest::Type(text.to_owned()))?;
        Ok(())
    }

    /// File pickers are held back while the run acts, so that none opens in front of the person.
    pub(super) fn hold_pickers(&mut self) {
        if self.world.is_some() && self.page(PageRequest::InterceptFiles(true)).is_ok() {
            self.holding = true;
        }
    }

    /// Lets the page's file pickers open again, for the person.
    pub(in super::super) fn release_pickers(&mut self) {
        if std::mem::take(&mut self.holding) {
            let _ = self.page(PageRequest::InterceptFiles(false));
        }
    }

    /// Whether a click just made opened a file picker, which was held back.
    pub(super) fn opened_picker(&self) -> bool {
        self.holding
            && self.wait(PICKER_SETTLE).is_ok()
            && self.take_chooser().is_ok_and(|asked| !asked.is_null())
    }

    /// Hands the page the file the upload names, and says which it was: straight to the file
    /// control the target is or holds, else through the picker a click on it opens.
    pub(super) fn upload(
        &mut self,
        action: &Action,
        world: i64,
        resource: &str,
        at: (f64, f64),
    ) -> Result<String, String> {
        let path = self
            .kit
            .run
            .file_for(resource)
            .ok_or_else(|| NO_FILE.to_owned())?
            .to_path_buf();
        let attached = format!("attached {}", self.label_of(&path));
        let file = path
            .to_str()
            .ok_or_else(|| "The file's path cannot be handed to the page.".to_owned())?
            .to_owned();
        // "seen" entries come from a picture and have no live DOM node.
        if let Some(target) = action
            .target
            .as_ref()
            .filter(|target| target.role != "seen")
            && self.set_file_control(world, target, &file)?
        {
            self.wait(ATTACHED_SETTLE)?;
            return Ok(attached);
        }
        self.hold_pickers();
        // A picker held for an earlier click is not this one's.
        self.take_chooser()?;
        let point = self.point(action, world, at)?;
        self.click(world, point, "left", 1, 0)?;
        let asked = self.wait_for_chooser()?;
        let node = asked["backendNodeId"]
            .as_i64()
            .ok_or_else(|| NO_CONTROL.to_owned())?;
        self.page(PageRequest::SetFiles {
            control: FileTarget::Node(node),
            path: file,
        })?;
        self.wait(ATTACHED_SETTLE)?;
        Ok(attached)
    }

    /// Hands the file to the file control the node is or holds. False when it is none, or would
    /// not take it, and the node is to be clicked as a person would.
    fn set_file_control(&self, world: i64, target: &Target, file: &str) -> Result<bool, String> {
        let found = self.page(PageRequest::FileControl {
            world,
            id: target.id,
            role: target.role.clone(),
            name: target.name.clone(),
        })?;
        let Some(control) = found
            .pointer("/result/objectId")
            .and_then(Value::as_str)
            .filter(|_| found.get("exceptionDetails").is_none())
        else {
            return Ok(false);
        };
        let disabled = self.page(PageRequest::FileDisabled(control.to_owned()))?;
        if disabled.pointer("/result/value").and_then(Value::as_bool) == Some(true) {
            return Err(DISABLED.into());
        }
        Ok(self
            .page(PageRequest::SetFiles {
                control: FileTarget::Object(control.to_owned()),
                path: file.to_owned(),
            })
            .is_ok())
    }

    fn take_chooser(&self) -> Result<Value, String> {
        self.page(PageRequest::TakeFileChooser)
    }

    fn wait_for_chooser(&self) -> Result<Value, String> {
        let deadline = Instant::now() + PICKER_WAIT;
        loop {
            let asked = self.take_chooser()?;
            if !asked.is_null() {
                return Ok(asked);
            }
            if Instant::now() >= deadline {
                return Err(NO_PICKER.into());
            }
            self.wait(PICKER_LOOK)?;
        }
    }

    /// Where the person keeps the file, else its name.
    fn label_of(&self, path: &Path) -> String {
        self.kit.run.label_of(path).map_or_else(
            || {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            },
            str::to_owned,
        )
    }
}
