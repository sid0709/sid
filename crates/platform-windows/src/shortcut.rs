//! `.lnk` shortcut files, for launchers that start Sid with some arguments (for example "Open
//! site as app").

use std::path::Path;

use crate::{Error, Result};

/// The longest description kept, in characters (a link's tooltip holds about 1,000).
const MAX_DESCRIPTION: usize = 1000;

/// Everything a shortcut holds, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Spec {
    pub(crate) link: String,
    pub(crate) target: String,
    pub(crate) arguments: String,
    pub(crate) description: String,
    pub(crate) icon: Option<(String, i32)>,
    pub(crate) app_id: Option<String>,
}

fn text<'a>(path: &'a Path, what: &str) -> Result<&'a str> {
    path.to_str()
        .filter(|text| !text.is_empty() && !text.contains('\0'))
        .ok_or_else(|| Error::invalid(format!("The {what} is not a valid path.")))
}

/// Checks the arguments of [`create`]: a link ends in `.lnk`, paths are Unicode without NUL, an
/// AppUserModelID has the documented form, and long descriptions are cut.
pub(crate) fn check(
    link: &Path,
    target: &Path,
    arguments: &str,
    description: &str,
    icon: Option<(&Path, i32)>,
    app_id: Option<&str>,
) -> Result<Spec> {
    let link = text(link, "shortcut")?;
    if !link.to_ascii_lowercase().ends_with(".lnk") {
        return Err(Error::invalid("A shortcut file must end in .lnk."));
    }
    let target = text(target, "shortcut target")?;
    if arguments.contains('\0') || description.contains('\0') {
        return Err(Error::invalid("A shortcut cannot hold a NUL character."));
    }
    let icon = icon
        .map(|(path, index)| text(path, "icon").map(|path| (path.to_owned(), index)))
        .transpose()?;
    if let Some(id) = app_id
        && (id.is_empty()
            || id.len() > 128
            || id.contains(char::is_whitespace)
            || id.contains('\0'))
    {
        return Err(Error::invalid(
            "An AppUserModelID has no spaces and at most 128 characters.",
        ));
    }
    Ok(Spec {
        link: link.to_owned(),
        target: target.to_owned(),
        arguments: arguments.to_owned(),
        description: description.chars().take(MAX_DESCRIPTION).collect(),
        icon,
        app_id: app_id.map(str::to_owned),
    })
}

/// Writes a shortcut file at `link` that starts `target` with `arguments`. The icon is the
/// target's own unless `icon` (a file and the index of the icon in it) says otherwise; `app_id`
/// groups the windows it starts under their own taskbar button. An existing file is replaced.
pub fn create(
    link: &Path,
    target: &Path,
    arguments: &str,
    description: &str,
    icon: Option<(&Path, i32)>,
    app_id: Option<&str>,
) -> Result<()> {
    imp::create(&check(link, target, arguments, description, icon, app_id)?)
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::{
        Win32::{
            Storage::EnhancedStorage::PKEY_AppUserModel_ID,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, IPersistFile,
            },
            UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
        },
        core::{IUnknown, Interface},
    };

    use super::Spec;
    use crate::{Result, native};

    pub(super) fn create(spec: &Spec) -> Result<()> {
        let _com = native::Com::init(COINIT_APARTMENTTHREADED);
        write(spec).map_err(|(call, error)| native::os(call, &error))
    }

    fn write(spec: &Spec) -> core::result::Result<(), (&'static str, windows::core::Error)> {
        // SAFETY: the class is the shell's own.
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }
                .map_err(|error| ("CoCreateInstance(ShellLink)", error))?;
        let target = native::wide(&spec.target);
        let arguments = native::wide(&spec.arguments);
        let description = native::wide(&spec.description);
        let (icon_path, icon_index) = spec
            .icon
            .as_ref()
            .map_or((spec.target.as_str(), 0), |(path, index)| {
                (path.as_str(), *index)
            });
        let icon_path = native::wide(icon_path);
        // SAFETY: every string is NUL-terminated and outlives its call.
        unsafe {
            link.SetPath(native::pcwstr(&target))
                .map_err(|error| ("SetPath", error))?;
            link.SetArguments(native::pcwstr(&arguments))
                .map_err(|error| ("SetArguments", error))?;
            link.SetIconLocation(native::pcwstr(&icon_path), icon_index)
                .map_err(|error| ("SetIconLocation", error))?;
            if description.len() > 1 {
                link.SetDescription(native::pcwstr(&description))
                    .map_err(|error| ("SetDescription", error))?;
            }
        }
        if let Some(directory) = Path::new(&spec.target).parent().and_then(Path::to_str) {
            let directory = native::wide(directory);
            // SAFETY: NUL-terminated and alive for the call.
            unsafe { link.SetWorkingDirectory(native::pcwstr(&directory)) }
                .map_err(|error| ("SetWorkingDirectory", error))?;
        }
        if let Some(id) = &spec.app_id {
            let store: IPropertyStore = link
                .cast()
                .map_err(|error| ("QueryInterface(IPropertyStore)", error))?;
            let value = native::string_variant(id).map_err(|error| ("PROPVARIANT", error))?;
            // SAFETY: the key and the value are live for the calls.
            unsafe {
                store
                    .SetValue(&PKEY_AppUserModel_ID, &value)
                    .map_err(|error| ("SetValue(AppUserModel.ID)", error))?;
                store.Commit().map_err(|error| ("Commit", error))?;
            }
        }
        let file: IPersistFile = link
            .cast()
            .map_err(|error| ("QueryInterface(IPersistFile)", error))?;
        let path = native::wide(&spec.link);
        // SAFETY: `path` is NUL-terminated and outlives the call.
        unsafe { file.Save(native::pcwstr(&path), true) }.map_err(|error| ("Save", error))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Spec;
    use crate::{Error, Result};

    pub(super) fn create(_spec: &Spec) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(arguments: &str, icon: Option<(&Path, i32)>, app_id: Option<&str>) -> Result<Spec> {
        check(
            Path::new(r"C:\Users\Ana\Desktop\Mail.lnk"),
            Path::new(r"C:\Sid\SID.exe"),
            arguments,
            "Open Mail",
            icon,
            app_id,
        )
    }

    #[test]
    fn a_valid_shortcut_is_kept_as_given() {
        let spec = ok("--app=https://mail.example/", None, Some("Sid.App.Mail")).unwrap();
        assert_eq!(spec.link, r"C:\Users\Ana\Desktop\Mail.lnk");
        assert_eq!(spec.target, r"C:\Sid\SID.exe");
        assert_eq!(spec.arguments, "--app=https://mail.example/");
        assert_eq!(spec.app_id.as_deref(), Some("Sid.App.Mail"));
        let with_icon = ok("", Some((Path::new(r"C:\icons\mail.ico"), 3)), None).unwrap();
        assert_eq!(with_icon.icon, Some((r"C:\icons\mail.ico".to_owned(), 3)));
    }

    #[test]
    fn the_file_must_be_a_link() {
        let error = check(
            Path::new(r"C:\x\Mail.txt"),
            Path::new(r"C:\Sid\SID.exe"),
            "",
            "",
            None,
            None,
        );
        assert!(matches!(error, Err(Error::Invalid(_))));
        let upper = check(
            Path::new(r"C:\x\MAIL.LNK"),
            Path::new(r"C:\Sid\SID.exe"),
            "",
            "",
            None,
            None,
        );
        assert!(upper.is_ok());
    }

    #[test]
    fn bad_ids_and_nul_characters_are_refused() {
        assert!(ok("", None, Some("has space")).is_err());
        assert!(ok("", None, Some("")).is_err());
        assert!(ok("", None, Some(&"x".repeat(129))).is_err());
        assert!(ok("a\0b", None, None).is_err());
        assert!(check(Path::new(""), Path::new("x"), "", "", None, None).is_err());
    }

    #[test]
    fn a_long_description_is_cut() {
        let long = "d".repeat(5000);
        let spec = check(
            Path::new(r"C:\a.lnk"),
            Path::new(r"C:\b.exe"),
            "",
            &long,
            None,
            None,
        )
        .unwrap();
        assert_eq!(spec.description.chars().count(), MAX_DESCRIPTION);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_are_unsupported() {
        let result = create(
            Path::new(r"C:\a.lnk"),
            Path::new(r"C:\b.exe"),
            "",
            "",
            None,
            None,
        );
        assert_eq!(result, Err(Error::Unsupported));
    }
}
