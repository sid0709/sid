use std::{io, path::Path};

use crate::session::{load_json, save_json};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ProfileIdentity {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub color: Option<u8>,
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
}
