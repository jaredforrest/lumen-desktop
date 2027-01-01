use super::*;
pub(super) struct Options {
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub keyboard: PathBuf,
    pub output: PathBuf,
    pub driver: Option<PathBuf>,
    pub font: Option<PathBuf>,
    pub effects: bool,
}
#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    output: Option<PathBuf>,
    driver: Option<PathBuf>,
    font: Option<PathBuf>,
    effects: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut args = env::args_os().skip(1);
    let mut parsed = Parsed::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                parsed.launcher = Some(PathBuf::from(args.next().ok_or("launcher")?))
            }
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("sway")?)),
            Some("--keyboard") => {
                parsed.keyboard = Some(PathBuf::from(args.next().ok_or("keyboard")?))
            }
            Some("--output") => parsed.output = Some(PathBuf::from(args.next().ok_or("output")?)),
            Some("--software-driver") => parsed.driver = Some(canonical(args.next(), "driver")?),
            Some("--font-config") => parsed.font = Some(canonical(args.next(), "font")?),
            Some("--effects") => parsed.effects = true,
            _ => return Err("Unknown composition fixture option".into()),
        }
    }
    resolve(parsed)
}
fn canonical(value: Option<std::ffi::OsString>, key: &str) -> Result<PathBuf> {
    Ok(fs::canonicalize(PathBuf::from(
        value.ok_or_else(|| key.to_owned())?,
    ))?)
}
fn resolve(parsed: Parsed) -> Result<Options> {
    let launcher = fs::canonicalize(parsed.launcher.ok_or("--launcher")?)?;
    let sway = fs::canonicalize(parsed.sway.ok_or("--sway")?)?;
    let keyboard = fs::canonicalize(parsed.keyboard.ok_or("--keyboard")?)?;
    for path in [&launcher, &sway, &keyboard] {
        ensure(
            path.starts_with("/nix/store"),
            "Immutable executable required",
        )?;
    }
    Ok(Options {
        launcher,
        sway,
        keyboard,
        output: parsed.output.ok_or("--output")?,
        driver: parsed.driver,
        font: parsed.font,
        effects: parsed.effects,
    })
}
pub(super) fn configure(
    f: &mut Session,
    driver: Option<PathBuf>,
    font: Option<PathBuf>,
    effects: bool,
) -> Result<()> {
    f.set(
        "PATH",
        format!(
            "{}:{}",
            env!("LUMEN_TEST_COMPOSITION_TOOLS"),
            f.env.get("PATH").ok_or("launcher PATH")?
        ),
    );
    f.set_many(&[
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_IM_MODULE", "wayland"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_NO_XDG_DESKTOP_PORTAL", "1"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if effects { "gles2" } else { "pixman" }),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if effects { "1" } else { "0" },
        ),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("LUMEN_TEST_LAYOUT", "de"),
    ]);
    if let Some(driver) = driver {
        ensure(driver.starts_with("/nix/store"), "Immutable driver")?;
        f.set("LIBGL_DRIVERS_PATH", s(&driver.join("lib/dri")));
        f.set(
            "__EGL_VENDOR_LIBRARY_FILENAMES",
            s(&driver.join("share/glvnd/egl_vendor.d/50_mesa.json")),
        );
        f.set("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe");
    }
    if let Some(font) = font {
        f.set("FONTCONFIG_FILE", s(&font));
    }
    Ok(())
}
pub(super) fn assets(f: &Session) -> Result<PathBuf> {
    let assets = f.out.join("assets");
    copy_tree(
        &PathBuf::from(f.env.get("LUMEN_DESKTOP_ASSETS").ok_or("assets")?),
        &assets,
    )?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = PathBuf::from(f.env.get("XDG_STATE_HOME").ok_or("state home")?)
        .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
    fs::write(
        appearance,
        json!({"font":palette["font"],"palette":palette["dark"],"preferences":{}}).to_string(),
    )?;
    // This instantiates only the real launcher with private synthetic services,
    // not the full shell or any hardware/account provider.
    fs::write(
        f.out.join("shell.qml"),
        include_str!("../../../composition.qml"),
    )?;
    Ok(assets)
}
pub(super) fn compositor(f: &mut Session, sway: &PathBuf) -> Result<PathBuf> {
    f.start_bus()?;
    let global = f.out.join("global-invocations");
    let config = f.out.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1100x900\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse \
                no\nfor_window [all] floating enable\nbindsym Control+Mod1+q exec touch {}\n",
            global.display()
        ),
    )?;
    f.launch(
        &s(&sway),
        &["--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    Ok(global)
}
pub(super) fn input(f: &mut Session, keyboard: &PathBuf) -> Result<(usize, usize)> {
    let keyboard_index = f.launch(&s(&keyboard), &[], "keyboard.log", true)?;
    wait("physical keyboard initialized", 10, || {
        Ok(fs::read_to_string(f.out.join("keyboard.log"))?
            .contains("ready")
            .then_some(()))
    })?;
    let ime = f.launch(
        env!("LUMEN_TEST_INPUT_METHOD"),
        &[],
        "input-method.log",
        true,
    )?;
    Ok((keyboard_index, ime))
}
pub(super) fn shell(f: &mut Session) -> Result<(u32, PathBuf)> {
    let shell = f.launch(
        "quickshell",
        &["-p", &s(&f.out.join("shell.qml"))],
        "shell.log",
        false,
    )?;
    let pid = f.child_pid(shell);
    wait("actual launcher IPC and editor constructed", 10, || {
        let v = state(&f, pid)?;
        Ok(v.get("query").is_some().then_some(()))
    })?;
    let shell_executable = fs::read_link(format!("/proc/{pid}/exe"))?;
    fs::write(
        f.out.join("shell-runtime-maps.txt"),
        fs::read(format!("/proc/{pid}/maps"))?,
    )?;
    reset(&f, pid)?;
    wait("real Wayland text input activated", 10, || {
        Ok(fs::read_to_string(f.out.join("input-method.log"))?
            .lines()
            .any(|line| line.starts_with("state ") && line.ends_with(" 1"))
            .then_some(()))
    })?;
    Ok((pid, shell_executable))
}
