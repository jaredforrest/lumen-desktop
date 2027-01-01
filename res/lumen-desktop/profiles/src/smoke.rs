use super::{
    Bridge, Command, Duration, File, Map, Path, ProfileResult, Stdio, SystemTime, UNIX_EPOCH,
    Value, atomic, env, fs, ini_read, json, load, object, symlink, thread, xdg,
};

mod windows;
use std::process::Child;
pub(super) fn smoke() -> ProfileResult<i32> {
    let policies = load(Path::new(
        &env::var("LUMEN_PROFILE_SMOKE_POLICIES")
            .map_err(|_| "LUMEN_PROFILE_SMOKE_POLICIES is missing")?,
    ))?;
    let fields = load(Path::new(
        &env::var("LUMEN_PROFILE_SMOKE_STATE_FIELDS")
            .map_err(|_| "LUMEN_PROFILE_SMOKE_STATE_FIELDS is missing")?,
    ))?;
    let cache_fields = load(Path::new(
        &env::var("LUMEN_PROFILE_CACHE_FIELDS")
            .map_err(|_| "LUMEN_PROFILE_CACHE_FIELDS is missing")?,
    ))?;
    let root = env::temp_dir().join(format!(
        "native-projection-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos()
    ));
    fs::create_dir(&root).map_err(|error| error.to_string())?;

    let result = run_apps(&root, &policies, &fields, &cache_fields);
    let _ = fs::remove_dir_all(&root);
    result
}

fn run_apps(
    root: &Path,
    policies: &Value,
    fields: &Value,
    cache_fields: &Value,
) -> ProfileResult<i32> {
    let apps = env::var("PROFILE_SMOKE_APPS")
        .unwrap_or_else(|_| "wordcraft,gridcraft,deckcraft,prism".into());
    for app in apps.split(',') {
        if !["wordcraft", "gridcraft", "deckcraft", "prism"].contains(&app) {
            return Err(format!("Unsupported smoke application: {app}"));
        }
        let app_root = root.join(app);
        let profile = app_root.join("profile");
        let state = app_root.join("state");
        let cache = app_root.join("cache");
        let bridge = Bridge::new(
            app,
            policies[app].clone(),
            fields[app].clone(),
            super::projection::Roots {
                profile: profile.clone(),
                state: state.clone(),
                cache: cache.clone(),
            },
            cache_fields.get(app).cloned().unwrap_or_else(|| json!({})),
        );
        bridge.prepare()?;
        if app == "prism" {
            project_prism(&bridge, app, cache_fields, policies)?;
        }
        let mut child = launch(app, &app_root, &profile, &cache, &state)?;
        let session = observe(&mut child, app, &bridge, policies);
        if child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_none()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        session?;
    }
    Ok(0)
}
fn project_prism(
    bridge: &Bridge,
    app: &str,
    cache_fields: &Value,
    policies: &Value,
) -> ProfileResult<()> {
    let real =
        ini_read(&xdg("XDG_DATA_HOME", ".local/share")?.join("PrismLauncher/prismlauncher.cfg"))?;
    let mut detected = Map::new();
    for key in object(&cache_fields[app]["prismlauncher.cfg"])?.keys() {
        detected.insert(
            key.clone(),
            real.get(key)
                .cloned()
                .unwrap_or(Value::String(String::new())),
        );
    }
    atomic(
        &bridge.cache.join("prismlauncher.cfg.derived"),
        &Value::Object(detected),
    )?;
    bridge.project(&policies[app])?;
    Ok(())
}
fn launch(
    app: &str,
    app_root: &Path,
    profile: &Path,
    cache: &Path,
    state: &Path,
) -> ProfileResult<Child> {
    let config_home = app_root.join("config");
    let data_home = app_root.join("data");
    fs::create_dir_all(&config_home).map_err(|error| error.to_string())?;
    fs::create_dir_all(&data_home).map_err(|error| error.to_string())?;
    if app == "prism" {
        symlink(profile, data_home.join("PrismLauncher")).map_err(|error| error.to_string())?;
    } else {
        symlink(profile, config_home.join(app)).map_err(|error| error.to_string())?;
    }
    let binary = if app == "prism" { "prismlauncher" } else { app };
    let log = File::create(app_root.join("launch.log")).map_err(|error| error.to_string())?;
    Command::new(binary)
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_CACHE_HOME", cache)
        .env("XDG_STATE_HOME", state)
        .env("XDG_DATA_HOME", &data_home)
        .stdout(Stdio::from(
            log.try_clone().map_err(|error| error.to_string())?,
        ))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|error| error.to_string())
}
fn observe(child: &mut Child, app: &str, bridge: &Bridge, policies: &Value) -> ProfileResult<()> {
    let status = windows::open_and_close(child, app)?;
    let observed = bridge.collect()?;
    let mut changes = Map::new();
    for (name, values) in object(&observed)? {
        let changed: Vec<String> = object(values)?
            .iter()
            .filter(|(key, value)| policies[app][name].get(*key) != Some(*value))
            .map(|(key, _)| key.clone())
            .collect();
        changes.insert(name.clone(), json!(changed));
    }
    println!(
        "{}",
        json!({"app":app,"exit":status.code().unwrap_or(1),"configFieldsChangedOnNormalClose":changes,
                "stateSaved":true})
    );
    Ok(())
}
