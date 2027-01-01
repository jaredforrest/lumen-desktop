use super::*;

pub(super) fn mirror(
    opt: &Options,
    vars: &BTreeMap<String, String>,
    package: &std::path::Path,
) -> Result<()> {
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
    Ok(())
}

pub(super) fn provider(opt: &Options, vars: &mut BTreeMap<String, String>) -> Result<PathBuf> {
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
    Ok(bin)
}

pub(super) fn prepend(vars: &mut BTreeMap<String, String>, bin: &Path) -> Result<()> {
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
