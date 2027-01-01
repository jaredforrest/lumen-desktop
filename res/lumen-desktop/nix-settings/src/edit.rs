use super::{
    File, OpenOptions, OpenOptionsExt, Path, PathBuf, SECTIONS, SettingsResult,
    SystemTime, UNIX_EPOCH, Value, Write, activate, build, env, fs, git_transaction, json_file,
    lock, merge_section, normalize_menu, normalize_settings, rebuild_system, required_env,
    serialize, successful,
};

pub(super) enum Target<'a> {
    Application(&'a str),
    Merge,
    Replace,
}

impl<'a> Target<'a> {
    fn new(application: Option<&'a str>, merge: bool) -> Self {
        match application {
            Some(app) => Self::Application(app),
            None if merge => Self::Merge,
            None => Self::Replace,
        }
    }
}

pub(super) fn update(
    mut values: Value,
    section: &str,
    value: Value,
    target: Target<'_>,
    expected: Option<&Value>,
) -> SettingsResult<Value> {
    if expected.is_some_and(|expected| values[section] != *expected) {
        return Err("Settings changed concurrently; edit was not applied".into());
    }
    if let Target::Application(app) = target {
        if section != "applicationPreferences" || values[section].get(app).is_none() {
            return Err("Unsupported application preferences".into());
        }
        values[section][app] = value;
    } else {
        values[section] = if matches!(target, Target::Merge) {
            merge_section(&values[section], &value)?
        } else {
            value
        };
    }
    Ok(values)
}
pub(super) fn candidate_path(source: &Path) -> SettingsResult<PathBuf> {
    let candidate = source
        .parent()
        .ok_or("Settings source has no parent")?
        .join(format!(
            ".desktop-settings-{}-{}.nix",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_nanos()
        ));
    Ok(candidate)
}
pub(super) fn write_candidate(candidate: &Path, values: &Value) -> SettingsResult<File> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(candidate)
        .map_err(|error| error.to_string())?;
    file.write_all(serialize(values)?.as_bytes())
        .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(file)
}
pub(super) fn set(
    section: &str,
    mut value: Value,
    application: Option<&str>,
    merge: bool,
    expected: Option<&Value>,
) -> SettingsResult<Value> {
    if section == "menuBar" {
        value = normalize_menu(value)?;
    }
    let target = Target::new(application, merge);
    if env::var_os("LUMEN_NIX_SETTINGS_DEPLOY").is_some_and(|item| !item.is_empty()) {
        return git_transaction(section, value, target, expected);
    }
    let _guard = lock()?;
    if !SECTIONS.contains(&section) {
        return Err("Unsupported Nix settings section".into());
    }
    let source = PathBuf::from(required_env("LUMEN_NIX_SETTINGS_SOURCE")?);
    let original = fs::read(&source).map_err(|error| error.to_string())?;
    let current = build(&source)?;
    if fs::read(&source).map_err(|error| error.to_string())? != original {
        return Err("The Nix source changed during evaluation; retry the edit".into());
    }
    let values = json_file(&current.join("settings.json"))?;

    let values = update(values, section, value, target, expected)?;
    let candidate = candidate_path(&source)?;
    let result = install(&candidate, &source, &values, &original);
    if candidate.exists() {
        let _ = fs::remove_file(candidate);
    }
    result
}

fn install(
    candidate: &Path,
    source: &Path,
    values: &Value,
    original: &[u8],
) -> SettingsResult<Value> {
    let _file = write_candidate(candidate, values)?;
    let bundle = build(&candidate)?;
    let system =
        if env::var_os("LUMEN_NIX_SETTINGS_BUILD_SOURCE").is_some_and(|value| !value.is_empty()) {
            Some(rebuild_system(&candidate)?)
        } else {
            None
        };
    if fs::read(&source).map_err(|error| error.to_string())? != original {
        return Err("The Nix source changed during validation; retry the edit".into());
    }
    fs::rename(&candidate, &source).map_err(|error| error.to_string())?;
    let activated = if let Some(system) = system {
        let previous =
            fs::canonicalize("/run/current-system").map_err(|error| error.to_string())?;
        successful(
            "pkexec",
            &[
                "/run/current-system/sw/bin/lumen-activate-settings",
                system.to_str().ok_or("Invalid system path")?,
                previous.to_str().ok_or("Invalid system path")?,
            ],
            300,
        )
        .map(|_| ())
    } else {
        activate(&bundle)
    };
    if let Err(error) = activated {
        fs::write(&source, &original)
            .map_err(|restore| format!("{error}; source restoration failed: {restore}"))?;
        return Err(error);
    }
    normalize_settings(json_file(&bundle.join("settings.json"))?)
}
