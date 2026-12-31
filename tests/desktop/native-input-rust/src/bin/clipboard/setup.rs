use super::*;

pub(super) fn environment(opt: &Options, f: &mut Session) -> Result<()> {
    f.set_many(&[
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("GLOBAL_MENU_ENABLED", "0"),
    ]);
    let documents = f.root.path().join("Documents");
    f.set(
        "LUMEN_SEARCH_ROOTS",
        serde_json::to_string(&vec![s(&documents)])?,
    );
    Ok(())
}

pub(super) fn tools(opt: &Options, f: &mut Session) -> Result<(PathBuf, PathBuf)> {
    let installed = which(
        "lumen-clipboard-history",
        f.env.get("PATH").ok_or("Launcher PATH missing")?,
    )?;
    let binary = f.root.path().join("bin");
    fs::create_dir(&binary)?;
    let cli = binary.join("lumen-clipboard-history");
    symlink(installed, &cli)?;
    let ctl = binary.join("systemctl");
    symlink(env::current_exe()?, &ctl)?;
    f.set(
        "PATH",
        format!(
            "{}:{}",
            binary.display(),
            f.env.get("PATH").cloned().unwrap_or_default()
        ),
    );
    f.set("CLIPBOARD_NATIVE_OUTPUT", s(&f.out));
    f.set(
        "LUMEN_CLIPBOARD_TEST_CLOCK_OFFSET",
        s(&f.out.join("clock-offset")),
    );
    f.set("LUMEN_CLIPBOARD_RETENTION_SECONDS", "60");
    f.set("LUMEN_CLIPBOARD_COMMAND", s(&cli));
    f.set("LUMEN_CLIPBOARD_OBSERVER", s(&opt.observer));
    f.set("LUMEN_CLIPBOARD_SYSTEMCTL", s(&ctl));
    Ok((cli, ctl))
}

pub(super) fn compositor(opt: &Options, f: &mut Session) -> Result<usize> {
    f.start_bus()?;
    let conf = f.out.join("sway.conf");
    fs::write(
        &conf,
        "output HEADLESS-1 resolution 1200x900\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
            no\ndefault_border none\nfor_window [app_id=\"org.quickshell\"] floating enable, move position 0 0\n",
    )?;
    f.launch(
        &s(&opt.sway),
        &["--unsupported-gpu", "-c", &s(&conf)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "600000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(&opt.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    Ok(pointer)
}

pub(super) fn shell(opt: &Options, f: &mut Session) -> Result<PathBuf> {
    let assets = f.out.join("assets");
    copy_tree(&opt.source, &assets)?;
    let palettes: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = f.root.path().join("state/lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().unwrap())?;
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palettes["font"],"palette":palettes["light"],"preferences":{
                        "mode":"light","reduceMotion":true}}),
        )?,
    )?;
    let qml = f.out.join("shell.qml");
    fs::write(&qml, include_str!("../../../clipboard.qml"))?;
    f.launch("quickshell", &["-p", &s(&qml)], "shell.log", false)?;
    Ok(qml)
}

impl Fixture {
    pub(super) fn new(opt: Options) -> Result<Self> {
        let mut f = Session::new(
            &opt.output,
            &opt.launcher,
            &opt.sway,
            "lumen-clipboard-native-",
        )?;
        environment(&opt, &mut f)?;

        let (cli, ctl) = tools(&opt, &mut f)?;

        let pointer = compositor(&opt, &mut f)?;

        let qml = shell(&opt, &mut f)?;

        let this = Self {
            f,
            opt,
            qml,
            cli,
            ctl,
            pointer,
            producer_number: 0,
        };
        wait("clipboard launcher", 12, || {
            let state = this.state()?;
            Ok((state["available"] == true && state["busy"] == false).then_some(()))
        })?;
        Ok(this)
    }
}
