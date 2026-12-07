//! The jump list of Sid's taskbar button: tasks that start a new window, and a category of
//! recently closed tabs.
//!
//! Every entry is a shell link to Sid's own executable. The tasks and the recent pages are plain
//! command lines (`--new-window`, a web address), so choosing one starts Sid, or hands the launch
//! to the Sid that is running (see `app/instance.rs`).

use std::path::Path;

use crate::{Error, Result};

/// The longest title or description, in characters.
const MAX_TEXT: usize = 120;
/// The longest address a recent page may have.
const MAX_URL: usize = 2048;
/// The most tasks a list shows.
const MAX_TASKS: usize = 10;
/// The category title when the caller gave none.
const DEFAULT_CATEGORY: &str = "Recently closed";
/// How many recent pages are put in the list, however many slots the person allows.
pub const MAX_RECENT: usize = 10;

/// A task: a link that starts Sid with some arguments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Task {
    pub title: String,
    /// A ready command line, as [`command_line`] makes one.
    pub arguments: String,
    /// The tooltip.
    pub description: String,
}

/// A recently closed page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Recent {
    pub title: String,
    pub url: String,
}

/// What the jump list holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JumpList {
    pub tasks: Vec<Task>,
    /// The title of the recent category, in the person's language.
    pub recent_title: String,
    pub recent: Vec<Recent>,
}

/// Joins arguments into one command line that `CommandLineToArgvW` (and the C runtime) split back
/// into exactly these arguments: an argument that is empty or holds a space, tab, newline or
/// quote is wrapped in quotes; backslashes before a quote are doubled and the quote is escaped.
pub fn command_line(arguments: &[&str]) -> String {
    arguments
        .iter()
        .map(|argument| quote(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return argument.to_owned();
    }
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    let mut backslashes = 0_usize;
    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            other => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(other);
                backslashes = 0;
            }
        }
    }
    // A backslash before the closing quote must not escape it.
    quoted.extend(std::iter::repeat_n('\\', backslashes * 2));
    quoted.push('"');
    quoted
}

fn clip(text: &str, limit: usize) -> String {
    text.trim().chars().take(limit).collect()
}

/// Only pages a person could have visited become launch arguments: never `javascript:`, `data:`
/// or anything that the command line of Sid could take for a flag.
fn launchable(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = ["http://", "https://", "file://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme));
    rest.is_some_and(|rest| !rest.is_empty())
        && url.len() <= MAX_URL
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// The list that is safe to hand to the shell: tasks without a title are dropped; recent pages
/// are kept only for `http`, `https` and `file` addresses, once each, the first `max_recent` of
/// them, with the address for a title when the page has none; all texts are cut to 120
/// characters.
pub fn normalize(list: &JumpList, max_recent: usize) -> JumpList {
    let tasks = list
        .tasks
        .iter()
        .filter_map(|task| {
            let title = clip(&task.title, MAX_TEXT);
            (!title.is_empty()).then(|| Task {
                title,
                arguments: task.arguments.trim().to_owned(),
                description: clip(&task.description, MAX_TEXT),
            })
        })
        .take(MAX_TASKS)
        .collect();
    let mut recent: Vec<Recent> = Vec::new();
    for page in &list.recent {
        if recent.len() >= max_recent {
            break;
        }
        let url = page.url.trim();
        if !launchable(url) || recent.iter().any(|seen| seen.url == url) {
            continue;
        }
        let title = clip(&page.title, MAX_TEXT);
        recent.push(Recent {
            title: if title.is_empty() {
                clip(url, MAX_TEXT)
            } else {
                title
            },
            url: url.to_owned(),
        });
    }
    let recent_title = clip(&list.recent_title, MAX_TEXT);
    JumpList {
        tasks,
        recent_title: if recent_title.is_empty() {
            DEFAULT_CATEGORY.to_owned()
        } else {
            recent_title
        },
        recent,
    }
}

/// Replaces the jump list of Sid's taskbar button. `exe` is the path of `SID.exe`. Pages that the
/// person removed from the list by hand are not put back. The list is cut to what the person's
/// Windows settings allow; it stays empty of pages when they turned recent items off.
pub fn set(exe: &Path, list: &JumpList) -> Result<()> {
    let exe = exe
        .to_str()
        .filter(|path| !path.is_empty() && !path.contains('\0'))
        .ok_or_else(|| Error::invalid("Sid\u{2019}s installation path is not valid."))?;
    imp::set(exe, list)
}

/// Removes Sid's jump list.
pub fn clear() -> Result<()> {
    imp::clear()
}

#[cfg(windows)]
mod imp {
    use std::collections::HashSet;

    use windows::{
        Win32::{
            Storage::EnhancedStorage::PKEY_Title,
            System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance},
            UI::Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
                PropertiesSystem::IPropertyStore,
                ShellLink,
            },
        },
        core::{IUnknown, Interface},
    };

    use super::{JumpList, MAX_RECENT, command_line, normalize};
    use crate::{APP_USER_MODEL_ID, Result, native};

    type Failure = windows::core::Error;

    pub(super) fn set(exe: &str, list: &JumpList) -> Result<()> {
        let _com = native::Com::init(COINIT_APARTMENTTHREADED);
        build(exe, list).map_err(|(call, error)| native::os(call, &error))
    }

    pub(super) fn clear() -> Result<()> {
        let _com = native::Com::init(COINIT_APARTMENTTHREADED);
        let id = native::wide(APP_USER_MODEL_ID);
        // SAFETY: the class is the shell's own, and `id` is NUL-terminated.
        let result = unsafe {
            CoCreateInstance::<_, ICustomDestinationList>(
                &DestinationList,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
            .and_then(|destinations| destinations.DeleteList(native::pcwstr(&id)))
        };
        result.map_err(|error| native::os("DeleteList", &error))
    }

    fn build(exe: &str, list: &JumpList) -> core::result::Result<(), (&'static str, Failure)> {
        let id = native::wide(APP_USER_MODEL_ID);
        // SAFETY: the class is the shell's own.
        let destinations: ICustomDestinationList =
            unsafe { CoCreateInstance(&DestinationList, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }
                .map_err(|error| ("CoCreateInstance(DestinationList)", error))?;
        // SAFETY: `id` is NUL-terminated and outlives the call.
        unsafe { destinations.SetAppID(native::pcwstr(&id)) }
            .map_err(|error| ("SetAppID", error))?;
        let mut slots = 0_u32;
        // SAFETY: `slots` is a valid out-parameter. The answer is the list of destinations the
        // person removed, which must not be added again.
        let removed: IObjectArray =
            unsafe { destinations.BeginList(&mut slots) }.map_err(|error| ("BeginList", error))?;
        // From here on the list is either committed or aborted.
        match fill(&destinations, &removed, slots, exe, list) {
            // SAFETY: the list was begun above.
            Ok(()) => unsafe { destinations.CommitList() }.map_err(|error| ("CommitList", error)),
            Err(failure) => {
                // SAFETY: the list was begun above.
                let _ = unsafe { destinations.AbortList() };
                Err(failure)
            }
        }
    }

    fn fill(
        destinations: &ICustomDestinationList,
        removed: &IObjectArray,
        slots: u32,
        exe: &str,
        list: &JumpList,
    ) -> core::result::Result<(), (&'static str, Failure)> {
        let exe = native::wide(exe);
        let list = normalize(list, (slots as usize).min(MAX_RECENT));
        let removed = removed_arguments(removed);

        if !list.tasks.is_empty() {
            let tasks = collection().map_err(|error| ("CoCreateInstance(Tasks)", error))?;
            for task in &list.tasks {
                let link = link(&exe, &task.arguments, &task.title, &task.description)
                    .map_err(|error| ("IShellLinkW", error))?;
                // SAFETY: `link` is a live COM object.
                unsafe { tasks.AddObject(&link) }.map_err(|error| ("AddObject", error))?;
            }
            // SAFETY: `tasks` is a live collection.
            unsafe { destinations.AddUserTasks(&tasks) }
                .map_err(|error| ("AddUserTasks", error))?;
        }

        let pages = collection().map_err(|error| ("CoCreateInstance(Recent)", error))?;
        let mut added = 0;
        for page in &list.recent {
            let arguments = command_line(&[&page.url]);
            if removed.contains(&arguments) {
                continue;
            }
            let Ok(link) = link(&exe, &arguments, &page.title, &page.url) else {
                continue;
            };
            // SAFETY: `link` is a live COM object.
            if unsafe { pages.AddObject(&link) }.is_ok() {
                added += 1;
            }
        }
        if added > 0 {
            let title = native::wide(&list.recent_title);
            // A refusal here (the person turned recent items off, say) must not lose the tasks.
            // SAFETY: `title` is NUL-terminated and `pages` is a live collection.
            let _ = unsafe { destinations.AppendCategory(native::pcwstr(&title), &pages) };
        }
        Ok(())
    }

    fn collection() -> windows::core::Result<IObjectCollection> {
        // SAFETY: the class is the shell's own.
        unsafe {
            CoCreateInstance(
                &EnumerableObjectCollection,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
        }
    }

    /// A shell link to Sid with the arguments, titled for the jump list.
    fn link(
        exe: &[u16],
        arguments: &str,
        title: &str,
        description: &str,
    ) -> windows::core::Result<IShellLinkW> {
        // SAFETY: the class is the shell's own.
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }?;
        let arguments = native::wide(arguments);
        let description = native::wide(description);
        // SAFETY: every string is NUL-terminated and outlives its call.
        unsafe {
            link.SetPath(native::pcwstr(exe))?;
            link.SetArguments(native::pcwstr(&arguments))?;
            link.SetIconLocation(native::pcwstr(exe), 0)?;
            if description.len() > 1 {
                link.SetDescription(native::pcwstr(&description))?;
            }
        }
        // The title is a property of the link, not a field of the interface.
        let store: IPropertyStore = link.cast()?;
        let title = native::string_variant(title)?;
        // SAFETY: the key and the value are live for the call.
        unsafe {
            store.SetValue(&PKEY_Title, &title)?;
            store.Commit()?;
        }
        Ok(link)
    }

    /// The arguments of the links the person removed from the list.
    fn removed_arguments(removed: &IObjectArray) -> HashSet<String> {
        let mut arguments = HashSet::new();
        // SAFETY: `removed` is a live array; a destination that is not a shell link is skipped.
        unsafe {
            let count = removed.GetCount().unwrap_or(0);
            for index in 0..count {
                let Ok(link) = removed.GetAt::<IShellLinkW>(index) else {
                    continue;
                };
                let mut buffer = [0_u16; 2048];
                if link.GetArguments(&mut buffer).is_ok() {
                    let end = buffer
                        .iter()
                        .position(|&unit| unit == 0)
                        .unwrap_or(buffer.len());
                    arguments.insert(String::from_utf16_lossy(&buffer[..end]));
                }
            }
        }
        arguments
    }
}

#[cfg(not(windows))]
mod imp {
    use super::JumpList;
    use crate::{Error, Result};

    pub(super) fn set(_exe: &str, _list: &JumpList) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn clear() -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests;
