use std::{
    fs,
    io::{self, Read as _, Write as _},
    path::Path,
    sync::Mutex,
    time::{Duration, SystemTime},
};

use adblock::{Engine, FilterSet, lists::ParseOptions};

const SOURCES: [&str; 3] = [
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
    "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
];

#[derive(Clone, Copy, Default)]
pub struct Status {
    pub updated: Option<SystemTime>,
    pub refreshing: bool,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    updated: None,
    refreshing: false,
});

pub fn status() -> Status {
    *STATUS.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn load_and_refresh(folder: &Path) {
    let file = folder.join("engine.dat");
    if let Ok(bytes) = fs::read(&file)
        && let Ok(updated) = fs::metadata(&file).and_then(|metadata| metadata.modified())
    {
        let mut engine = Engine::default();
        if engine.deserialize(&bytes).is_ok() {
            super::install(engine);
            STATUS
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .updated = Some(updated);
            if updated
                .elapsed()
                .is_ok_and(|age| age < Duration::from_secs(86_400))
            {
                return;
            }
        }
    }
    let _ = refresh(folder);
}

pub fn refresh(folder: &Path) -> Result<(), String> {
    {
        let mut status = STATUS.lock().unwrap_or_else(|error| error.into_inner());
        if status.refreshing {
            return Err("Sid is already updating the filter lists.".into());
        }
        status.refreshing = true;
    }
    let result = fetch_filters().and_then(|engine| {
        save(folder, &engine).map_err(|_| "Could not save the filter lists on this computer.")?;
        super::install(engine);
        Ok(())
    });
    let mut status = STATUS.lock().unwrap_or_else(|error| error.into_inner());
    status.refreshing = false;
    if result.is_ok() {
        status.updated = Some(SystemTime::now());
    }
    result
}

fn fetch_filters() -> Result<Engine, String> {
    let client: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .build()
        .into();
    let mut filters = FilterSet::new(false);
    for url in SOURCES {
        let mut response = client
            .get(url)
            .call()
            .map_err(|_| "Could not download the filter lists.")?;
        let mut text = String::new();
        response
            .body_mut()
            .with_config()
            .limit(8 * 1024 * 1024)
            .reader()
            .read_to_string(&mut text)
            .map_err(|_| "Could not read the filter lists.")?;
        if !text
            .lines()
            .any(|line| line.starts_with("||") || line.starts_with("@@"))
        {
            return Err("A filter list was empty or invalid.".into());
        }
        filters.add_filter_list(text, ParseOptions::default());
    }
    Ok(Engine::new_with_filter_set(filters))
}

fn save(folder: &Path, engine: &Engine) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(&engine.serialize())?;
    file.as_file().sync_all()?;
    file.persist(folder.join("engine.dat"))?;
    Ok(())
}
