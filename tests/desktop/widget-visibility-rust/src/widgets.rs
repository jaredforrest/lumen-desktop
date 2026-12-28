use super::*;
pub(super) fn calendar(opt: &Options, vars: &mut Environment, package: &Path) -> Result<PathBuf> {
    let mirror = opt.output.join("calendar");
    let fixture_events = package.join("fixture_calendar_events.nu");
    let events = Command::new("nu")
        .arg(&fixture_events)
        .arg(&mirror)
        .env_clear()
        .envs(&*vars)
        .output()?;
    require(
        events.status.success(),
        format!(
            "Calendar mirror failed: {}",
            String::from_utf8_lossy(&events.stderr)
        ),
    )?;
    let real = fs::canonicalize(&opt.calendar_runtime)?;
    require(real.is_file(), "Rust calendar runtime unavailable")?;
    let bin = opt.output.join("bin");
    fs::create_dir_all(&bin)?;
    symlink(env::current_exe()?, bin.join("lumen-calendar"))?;
    vars.insert("LUMEN_CALENDAR_REAL".into(), real.display().to_string());
    vars.insert(
        "LUMEN_CALENDAR_FIXTURE".into(),
        opt.output.display().to_string(),
    );
    vars.insert("LUMEN_CALENDAR_TIMEZONE".into(), "Europe/London".into());
    vars.insert("TZ".into(), "Europe/London".into());
    vars.insert("CALENDAR_DESKTOP_PREFIX".into(), "lumen".into());
    vars.insert("CALENDAR_UID_SUFFIX".into(), "@lumen-desktop.local".into());
    vars.insert("GLOBAL_MENU_ENABLED".into(), "1".into());
    vars.insert(
        "LUMEN_COMPOSITOR_EFFECTS".into(),
        if opt.effects { "1" } else { "0" }.into(),
    );
    vars.insert(
        "LUMEN_MENU_BRIDGE".into(),
        vars.get("GLOBAL_MENU_BRIDGE")
            .ok_or("Menu bridge missing")?
            .clone(),
    );
    Ok(bin)
}
pub(super) fn preferences(vars: &mut Environment, bin: PathBuf) -> Result<()> {
    let desktop_items: Vec<Value> = ["small", "medium", "large"]
        .iter()
        .map(|size| {
            json!({
                "id":format!("calendar-{size}"),"type":"calendar","size":size,
                "style":"month","output":"HEADLESS-1","positions":{}
            })
        })
        .chain(["small", "medium", "large"].iter().map(|size| {
            json!({
                "id":format!("clock-{size}"),"type":"clock","size":size,
                "style":"month","hourCycle":"24","output":"HEADLESS-2","positions":{}
            })
        }))
        .collect();
    let preferences = json!({
        "desktopVisible":true,"desktopColor":"auto","reduceTransparency":false,
        "desktopItems":desktop_items
    });
    let state_home = PathBuf::from(vars.get("XDG_STATE_HOME").ok_or("State home missing")?);
    let widget_settings = state_home.join("lumen-desktop/session/notification-centre.json");
    fs::create_dir_all(
        widget_settings
            .parent()
            .ok_or("Widget settings parent missing")?,
    )?;
    save_json(&widget_settings, &preferences)?;
    vars.insert(
        "PATH".into(),
        format!(
            "{}:{}",
            bin.display(),
            vars.get("PATH").ok_or("PATH missing")?
        ),
    );
    Ok(())
}
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let to = target.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &to)?;
        } else if path.is_file() {
            fs::copy(&path, &to)?;
        } else {
            return Err(fail("Unsupported asset"));
        }
    }
    Ok(())
}
