use super::environment::*;
use super::*;
impl Fixture {
    pub(super) fn new(options: Options) -> Result<Self> {
        let launcher = immutable(&options.launcher)?;
        let sway = immutable(&options.sway)?;
        require(!options.output.exists(), "Fresh output directory required")?;
        fs::create_dir_all(&options.output)?;
        fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
        let output = fs::canonicalize(options.output)?;
        let private = PrivateRoot::new()?;
        let mut values = environment(&launcher, &private)?;
        let bus = bus(&private, &mut values, &output)?;
        let mut fixture = Self {
            output,
            private,
            values,
            scene: PathBuf::new(),
            processes: vec![Managed(bus)],
        };
        compositor(&mut fixture, &sway)?;
        windows(&mut fixture)?;
        gate(&mut fixture)?;
        scene(&mut fixture)?;
        Ok(fixture)
    }
}
fn compositor(fixture: &mut Fixture, sway: &Path) -> Result<()> {
    let sway_config = fixture.private.0.join("sway.conf");
    fs::write(
        &sway_config,
        "output * resolution 1200x800\nseat seat0 fallback true\n",
    )?;
    fixture.launch(
        sway,
        &[
            "--unsupported-gpu",
            "-c",
            sway_config.to_str().ok_or("Sway config invalid")?,
        ],
        "sway.log",
    )?;
    let runtime = PathBuf::from(&fixture.values["XDG_RUNTIME_DIR"]);
    let sock = wait("compositor IPC", || first_file(&runtime, "sway-ipc", ""))?;
    fixture
        .values
        .insert("SWAYSOCK".into(), sock.display().to_string());
    let display = wait("private display", || {
        first_file(&runtime, "wayland-", ".lock")
    })?;
    fixture.values.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
fn windows(fixture: &mut Fixture) -> Result<()> {
    fixture.launch(
        &program("foot", &fixture.values)?,
        &[
            "-o",
            "resize-by-cells=no",
            "--app-id=overview-source",
            "sleep",
            "180",
        ],
        "source.log",
    )?;
    fixture.launch(
        &program("foot", &fixture.values)?,
        &[
            "-o",
            "resize-by-cells=no",
            "--app-id=overview-bystander",
            "sleep",
            "180",
        ],
        "bystander.log",
    )?;
    wait("two native source windows", || {
        Ok((fixture.windows()?.len() == 2).then_some(()))
    })?;
    Ok(())
}
fn gate(fixture: &mut Fixture) -> Result<()> {
    let real = program("lumen-window-overview", &fixture.values)?;
    symlink(
        env::current_exe()?,
        fixture.private.0.join("lumen-window-overview"),
    )?;
    fixture
        .values
        .insert("LUMEN_REAL_OVERVIEW".into(), real.display().to_string());
    fixture.values.insert(
        "LUMEN_OVERVIEW_GATE_ROOT".into(),
        fixture.private.0.display().to_string(),
    );
    fixture.values.insert(
        "PATH".into(),
        format!("{}:{}", fixture.private.0.display(), fixture.values["PATH"]),
    );
    Ok(())
}
fn scene(fixture: &mut Fixture) -> Result<()> {
    copy_tree(
        &env::current_dir()?.join("res/lumen-desktop"),
        &fixture.private.0.join("lumen-desktop"),
    )?;
    let appearance =
        Path::new(&fixture.values["XDG_STATE_HOME"]).join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent missing")?)?;
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"palette":{"background":"#f2f2f4","surface":"#ffffff","field":"#e5e5e8","text":"#202023",
                        "muted":"#6b6b70","border":"#c8c8ce","hover":"#dedee3","accent":"#007aff",
                        "selectedText":"#ffffff"},"font":"sans-serif","preferences":{}}),
        )?,
    )?;
    let source = env::current_exe()?
        .parent()
        .ok_or("Executable parent missing")?
        .parent()
        .ok_or("Package root missing")?
        .join("share/lumen-window-overview-fixture/fixture.qml");
    fixture.scene = fixture.private.0.join("shell.qml");
    fs::copy(source, &fixture.scene)?;
    let scene = fixture.scene.display().to_string();
    fixture.launch(
        &program("quickshell", &fixture.values)?,
        &["-p", &scene],
        "overview.log",
    )?;
    wait("initial overview service", || {
        Ok((fixture.status().ok().is_some_and(|s| s["visible"] == false)).then_some(()))
    })?;
    Ok(())
}
