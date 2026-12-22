use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn config_dir() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME is not set"))?;
    Ok(home.join(".config/dvim"))
}

pub(crate) fn record_recent(path: &Path) {
    let Ok(dir) = config_dir() else { return };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join("recent.json");
    let mut paths: Vec<String> = fs::read(&file)
        .ok()
        .and_then(|data| serde_json::from_slice::<Vec<String>>(&data).ok())
        .unwrap_or_default();
    let entry = path.to_string_lossy().into_owned();
    paths.retain(|existing| existing != &entry);
    paths.insert(0, entry);
    paths.truncate(12);
    let _ = fs::write(file, serde_json::to_vec_pretty(&paths).unwrap_or_default());
}

pub(crate) fn recent_paths() -> Vec<PathBuf> {
    let Ok(dir) = config_dir() else {
        return Vec::new();
    };
    fs::read(dir.join("recent.json"))
        .ok()
        .and_then(|data| serde_json::from_slice::<Vec<String>>(&data).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .filter(|path| path.exists())
        .take(5)
        .collect()
}

pub(crate) fn load_keymaps() -> BTreeMap<char, String> {
    let Ok(dir) = config_dir() else {
        return BTreeMap::new();
    };
    fs::read(dir.join("keymaps.json"))
        .ok()
        .and_then(|data| serde_json::from_slice::<BTreeMap<String, String>>(&data).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(key, command)| {
            let mut chars = key.chars();
            let ch = chars.next()?;
            chars.next().is_none().then_some((ch, command))
        })
        .collect()
}

pub(crate) fn save_keymaps(maps: &BTreeMap<char, String>) -> io::Result<()> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir)?;
    let encoded: BTreeMap<String, String> = maps
        .iter()
        .map(|(key, command)| (key.to_string(), command.clone()))
        .collect();
    fs::write(
        dir.join("keymaps.json"),
        serde_json::to_vec_pretty(&encoded).map_err(|error| io::Error::other(error.to_string()))?,
    )
}

pub(crate) fn profile_names() -> Vec<String> {
    profile_data()
        .get("profiles")
        .and_then(Value::as_object)
        .map(|profiles| profiles.keys().cloned().collect())
        .unwrap_or_default()
}

pub(crate) fn save_profile(name: &str, plugins: &[String]) -> io::Result<()> {
    validate_profile_name(name)?;
    let mut data = profile_data();
    if !data.is_object() {
        data = json!({});
    }
    let root = data.as_object_mut().expect("object created");
    let profiles = root.entry("profiles").or_insert_with(|| json!({}));
    profiles
        .as_object_mut()
        .ok_or_else(|| io::Error::other("invalid plugin profiles file"))?
        .insert(name.to_owned(), json!(plugins));
    write_profile_data(&data)
}

pub(crate) fn activate_profile(name: Option<&str>) -> io::Result<()> {
    let mut data = profile_data();
    if let Some(name) = name {
        validate_profile_name(name)?;
        if data
            .pointer(&format!("/profiles/{name}"))
            .and_then(Value::as_array)
            .is_none()
        {
            return Err(io::Error::other(format!(
                "plugin profile not found: {name}"
            )));
        }
        data["active"] = json!(name);
    } else {
        data["active"] = Value::Null;
    }
    write_profile_data(&data)
}

pub(crate) fn active_profile_plugins() -> Option<Vec<String>> {
    let data = profile_data();
    let name = data.get("active")?.as_str()?;
    data.pointer(&format!("/profiles/{name}"))?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into()
}

pub(crate) fn active_profile_name() -> Option<String> {
    profile_data()
        .get("active")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn profile_data() -> Value {
    config_dir()
        .ok()
        .and_then(|dir| fs::read(dir.join("plugin-profiles.json")).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_else(|| json!({"profiles": {}}))
}

fn write_profile_data(data: &Value) -> io::Result<()> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("plugin-profiles.json"),
        serde_json::to_vec_pretty(data).map_err(|error| io::Error::other(error.to_string()))?,
    )
}

fn validate_profile_name(name: &str) -> io::Result<()> {
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return Err(io::Error::other(
            "profile name may use letters, numbers, - and _",
        ));
    }
    Ok(())
}
