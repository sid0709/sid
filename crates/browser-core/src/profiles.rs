use std::{io, path::Path};

use crate::{
    IpProtection, IpProtectionMode, ProxySettings,
    session::{load_json, save_json},
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ProfileIdentity {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub color: Option<u8>,
    /// Whether this profile's tabs block ads and trackers, with the blocker set up in
    /// Settings. Absent while they do, as they do by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks_ads: Option<bool>,
    /// Where this profile's pages go out from, when not from this computer's own address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxySettings>,
    /// The regular profile's optional authenticated Sid relay. Kept beside the custom proxy so
    /// the route can be set before Chromium opens the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_protection: Option<IpProtection>,
    /// The picture of the account the profile signed in with, as Chrome shows the Google account's: a small square
    /// PNG, in base64 ([`is_picture`]). It stands for the profile in place of its color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// The longest picture a profile keeps, in base64 characters.
pub const MAX_PICTURE: usize = 64 * 1024;

/// Whether `text` may be a profile's picture: base64, and no longer than [`MAX_PICTURE`].
pub fn is_picture(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_PICTURE
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

impl ProfileIdentity {
    pub fn blocks(&self) -> bool {
        self.blocks_ads.unwrap_or(true)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ProfileDirectory {
    profiles: Vec<ProfileIdentity>,
    next_id: u64,
    pub show_on_startup: bool,
    pub last_used: u64,
}

impl ProfileDirectory {
    pub fn load(path: &Path, default_name: String) -> io::Result<Self> {
        Ok(load_json(path)?.unwrap_or_else(|| Self {
            profiles: vec![ProfileIdentity {
                id: 0,
                name: default_name,
                color: None,
                blocks_ads: None,
                proxy: None,
                ip_protection: None,
                picture: None,
            }],
            next_id: 1,
            show_on_startup: false,
            last_used: 0,
        }))
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }

    pub fn profiles(&self) -> &[ProfileIdentity] {
        &self.profiles
    }

    pub fn get(&self, id: u64) -> Option<&ProfileIdentity> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn add(&mut self, name: &str) -> io::Result<u64> {
        let id = self.next_id;
        let name = self.validate_name(name, None)?;
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("No more profile IDs"))?;
        self.profiles.push(ProfileIdentity {
            id,
            name,
            color: None,
            blocks_ads: None,
            proxy: None,
            ip_protection: None,
            picture: None,
        });
        Ok(id)
    }

    pub fn rename(&mut self, id: u64, name: &str) -> io::Result<()> {
        let name = self.validate_name(name, Some(id))?;
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or_else(|| io::Error::other("This profile is no longer available"))?
            .name = name;
        Ok(())
    }

    pub fn set_color(&mut self, id: u64, color: Option<u8>) -> io::Result<()> {
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or_else(|| io::Error::other("This profile is no longer available"))?
            .color = color;
        Ok(())
    }

    /// Sets the profile's picture, or takes it away. One that is not a picture is refused.
    pub fn set_picture(&mut self, id: u64, picture: Option<String>) -> io::Result<()> {
        if picture.as_deref().is_some_and(|text| !is_picture(text)) {
            return Err(io::Error::other("This picture cannot be used"));
        }
        self.profile_mut(id)?.picture = picture;
        Ok(())
    }

    pub fn set_blocks_ads(&mut self, id: u64, blocks: bool) -> io::Result<()> {
        self.profile_mut(id)?.blocks_ads = (!blocks).then_some(false);
        Ok(())
    }

    pub fn set_proxy(&mut self, id: u64, proxy: Option<ProxySettings>) -> io::Result<()> {
        let profile = self.profile_mut(id)?;
        if proxy.is_some()
            && profile
                .ip_protection
                .as_ref()
                .is_some_and(|settings| settings.mode != IpProtectionMode::Off)
        {
            return Err(io::Error::other(
                "Turn off IP protection before using a profile proxy.",
            ));
        }
        profile.proxy = proxy;
        Ok(())
    }

    pub fn set_ip_protection(&mut self, id: u64, settings: IpProtection) -> io::Result<()> {
        let profile = self.profile_mut(id)?;
        if settings.mode != IpProtectionMode::Off && profile.proxy.is_some() {
            return Err(io::Error::other(
                "Turn off the profile proxy before using IP protection.",
            ));
        }
        profile.ip_protection = (settings != IpProtection::default()).then_some(settings);
        Ok(())
    }

    fn profile_mut(&mut self, id: u64) -> io::Result<&mut ProfileIdentity> {
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or_else(|| io::Error::other("This profile is no longer available"))
    }

    pub fn remove(&mut self, id: u64) {
        if id != 0 {
            self.profiles.retain(|profile| profile.id != id);
            if self.last_used == id {
                self.last_used = 0;
            }
        }
    }

    fn validate_name(&self, name: &str, id: Option<u64>) -> io::Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(io::Error::other("Enter a profile name"));
        }
        if name.chars().count() > 64 {
            return Err(io::Error::other("Use 64 characters or fewer"));
        }
        if self
            .profiles
            .iter()
            .any(|profile| Some(profile.id) != id && profile.name.eq_ignore_ascii_case(name))
        {
            return Err(io::Error::other("A profile with this name already exists"));
        }
        Ok(name.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::ProfileDirectory;
    use crate::{IpProtection, IpProtectionMode, ProxyKind, ProxySettings};

    #[test]
    fn a_profile_keeps_its_blocking_and_proxy_and_older_files_read() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles.json");
        std::fs::write(
            &path,
            r#"{"profiles":[{"id":0,"name":"Default"}],"next_id":1,"show_on_startup":false,"last_used":0}"#,
        )
        .unwrap();
        let mut directory = ProfileDirectory::load(&path, "Ignored".into()).unwrap();
        assert!(directory.get(0).unwrap().blocks());
        assert!(directory.get(0).unwrap().proxy.is_none());

        let work = directory.add("Work").unwrap();
        let proxy = ProxySettings {
            kind: ProxyKind::Socks5,
            host: "proxy.example".into(),
            port: 1080,
            username: "ann".into(),
        };
        directory.set_blocks_ads(work, false).unwrap();
        directory.set_proxy(work, Some(proxy.clone())).unwrap();
        assert!(directory.set_blocks_ads(99, false).is_err());
        directory.save(&path).unwrap();

        let restored = ProfileDirectory::load(&path, "Ignored".into()).unwrap();
        assert!(!restored.get(work).unwrap().blocks());
        assert_eq!(restored.get(work).unwrap().proxy.as_ref(), Some(&proxy));
    }

    #[test]
    fn a_picture_is_kept_taken_away_and_a_bad_one_refused() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles.json");
        let mut profiles = ProfileDirectory::load(&path, "Personal".into()).unwrap();
        profiles
            .set_picture(0, Some("iVBORw0KGgo=".into()))
            .unwrap();
        profiles.save(&path).unwrap();
        let loaded = ProfileDirectory::load(&path, "Personal".into()).unwrap();
        assert_eq!(
            loaded.get(0).unwrap().picture.as_deref(),
            Some("iVBORw0KGgo=")
        );
        for bad in ["", "<svg onload=x>", &"A".repeat(super::MAX_PICTURE + 1)] {
            assert!(profiles.set_picture(0, Some(bad.into())).is_err());
        }
        assert!(profiles.set_picture(9, Some("AAAA".into())).is_err());
        profiles.set_picture(0, None).unwrap();
        profiles.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("picture"));
    }

    #[test]
    fn profile_ids_and_startup_choice_survive_rename_and_removal() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles.json");
        let mut directory = ProfileDirectory::load(&path, "Default".into()).unwrap();
        let work = directory.add(" Work ").unwrap();
        assert!(directory.add("work").is_err());
        directory.rename(work, "Studio").unwrap();
        directory.last_used = work;
        directory.show_on_startup = true;
        directory.save(&path).unwrap();

        let mut restored = ProfileDirectory::load(&path, "Ignored".into()).unwrap();
        assert_eq!(restored.get(work).unwrap().name, "Studio");
        assert_eq!(restored.last_used, work);
        assert!(restored.show_on_startup);
        restored.remove(work);
        restored.remove(0);
        assert_eq!(restored.get(0).unwrap().name, "Default");
        assert!(restored.get(work).is_none());
        assert_eq!(restored.last_used, 0);
        assert!(restored.add("Studio").unwrap() > work);
    }

    #[test]
    fn ip_protection_is_per_profile_persistent_and_excludes_custom_proxies() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles.json");
        let mut directory = ProfileDirectory::load(&path, "Default".into()).unwrap();
        assert!(directory.get(0).unwrap().ip_protection.is_none());
        let work = directory.add("Work").unwrap();
        let protection = IpProtection {
            mode: IpProtectionMode::All,
            relay: "https://relay.example:8443".into(),
            direct_on_failure: false,
        };
        directory
            .set_ip_protection(work, protection.clone())
            .unwrap();
        let proxy = ProxySettings {
            kind: ProxyKind::Socks5,
            host: "proxy.example".into(),
            port: 1080,
            username: String::new(),
        };
        assert!(directory.set_proxy(work, Some(proxy.clone())).is_err());
        directory.save(&path).unwrap();
        let mut restored = ProfileDirectory::load(&path, "Default".into()).unwrap();
        assert_eq!(
            restored.get(work).unwrap().ip_protection.as_ref(),
            Some(&protection)
        );
        restored
            .set_ip_protection(work, IpProtection::default())
            .unwrap();
        restored.set_proxy(work, Some(proxy)).unwrap();
        assert!(restored.set_ip_protection(work, protection).is_err());
    }
}
