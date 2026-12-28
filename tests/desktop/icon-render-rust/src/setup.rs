use super::*;
impl Fixture {
    pub(super) fn new(opt: Opt) -> Result<(Self, Value, Vec<PathBuf>, Vec<String>)> {
        let runtime = PathBuf::from(env::var("XDG_RUNTIME_DIR")?);
        let mut vars = environment(&opt)?;
        let (shell, provider_records) = providers(&opt)?;
        applications(&opt, &shell, &mut vars)?;
        let (catalogue, symbols) = catalogue(&shell)?;
        let qml = opt.output.join("grid.qml");
        let source = include_str!("../grid.qml")
            .replace("__SYMBOLS__", &serde_json::to_string(&symbols)?)
            .replace(
                "__ICONS__",
                &serde_json::to_string(
                    &catalogue
                        .iter()
                        .map(|v| v.display().to_string())
                        .collect::<Vec<_>>(),
                )?,
            );
        fs::write(&qml, source)?;
        Ok((
            Self {
                opt,
                env: vars,
                runtime,
                qml,
                shell,
                processes: Vec::new(),
            },
            provider_records,
            catalogue,
            symbols,
        ))
    }
}
fn environment(opt: &Opt) -> Result<BTreeMap<String, String>> {
    let out = Command::new(&opt.launcher).arg("--print-env0").output()?;
    require(out.status.success(), "launcher environment")?;
    let mut vars = read_env0(&out.stdout)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", "pixman"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_SEARCH_ROOTS", "[]"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
    ] {
        vars.insert(key.into(), value.into());
    }
    vars.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        opt.output.join("appearance.json").display().to_string(),
    );
    vars.insert(
        "XDG_DATA_DIRS".into(),
        vars.get("XDG_DATA_HOME").ok_or("XDG_DATA_HOME")?.clone(),
    );
    for key in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(key);
    }
    Ok(vars)
}
fn providers(opt: &Opt) -> Result<(PathBuf, Value)> {
    let shell = opt.output.join("assets/shell");
    copy_tree(
        opt.assets.parent().ok_or("assets parent")?,
        shell.parent().ok_or("shell parent")?,
    )?;
    let providers = Command::new(FIXTURE_PROVIDERS)
        .arg("isolate")
        .arg(&shell)
        .arg(&opt.output)
        .output()?;
    require(
        providers.status.success(),
        format!(
            "provider isolation: {}",
            String::from_utf8_lossy(&providers.stderr)
        ),
    )?;
    let provider_records: Value = serde_json::from_slice(&providers.stdout)?;
    Ok((shell, provider_records))
}
fn applications(opt: &Opt, shell: &Path, vars: &mut BTreeMap<String, String>) -> Result<()> {
    let bin = opt.output.join("bin");
    fs::create_dir(&bin)?;
    symlink(env::current_exe()?, bin.join("lumen-calendar"))?;
    vars.insert(
        "PATH".into(),
        format!("{}:{}", bin.display(), vars.get("PATH").ok_or("PATH")?),
    );
    let apps = Path::new(vars.get("XDG_DATA_HOME").ok_or("XDG_DATA_HOME")?).join("applications");
    fs::create_dir_all(&apps)?;
    for (name, icon) in [
        ("Calendar", "calendar"),
        ("Notes", "notes"),
        ("Reminders", "reminders"),
    ] {
        fs::write(
            apps.join(format!("org.example.{name}.desktop")),
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=false\nIcon={}\n",
                shell
                    .join("reference-icons")
                    .join(format!("{icon}.svg"))
                    .display()
            ),
        )?;
    }
    Ok(())
}
fn catalogue(shell: &Path) -> Result<(Vec<PathBuf>, Vec<String>)> {
    let mut catalogue = Vec::new();
    for directory in ["icons", "reference-icons"] {
        for e in fs::read_dir(shell.join(directory))? {
            let p = e?.path();
            if p.extension().is_some_and(|s| s == "svg") {
                catalogue.push(p);
            }
        }
    }
    catalogue.sort();
    require(!catalogue.is_empty(), "empty icon catalogue")?;
    let glyph_source = text(&shell.join("SystemGlyph.qml"))?;
    let re = Regex::new(r#"name==="([^\"]+)""#)?;
    let mut symbols: Vec<String> = re
        .captures_iter(&glyph_source)
        .map(|c| c[1].to_string())
        .collect();
    symbols.sort();
    symbols.dedup();
    require(!symbols.is_empty(), "empty glyph catalogue")?;
    Ok((catalogue, symbols))
}
