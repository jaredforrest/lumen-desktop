use super::*;
pub(super) fn configure(ctx: &mut Context) {
    for (name, value) in [
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", "generic"),
        ("QT_QUICK_BACKEND", "software"),
        ("QT_ACCESSIBILITY", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("WLR_BACKENDS", "headless"),
        (
            "WLR_RENDERER",
            if ctx.opt.effects { "gles2" } else { "pixman" },
        ),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if ctx.opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("GLOBAL_MENU_ENABLED", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
    ] {
        ctx.vars.insert(name.into(), value.into());
    }
    for name in ["WAYLAND_DISPLAY", "SWAYSOCK", "DISPLAY"] {
        ctx.vars.remove(name);
    }
}
pub(super) fn route(ctx: &Context, out: &Path) -> Result<(PathBuf, PathBuf)> {
    let (pidfile, locator) = locator(ctx, out)?;
    let action_path = ctx.opt.action.as_ref().ok_or("Installed action required")?;
    let action_text = fs::read_to_string(action_path)?;
    let re = Regex::new(r"/nix/store/[^\s]+/bin/lumen-shell-ipc")?;
    let ipc_path = re
        .find(&action_text)
        .ok_or("Installed router path missing")?
        .as_str();
    let original_ipc = fs::read_to_string(ipc_path)?;
    let (systemctl, modified_ipc) = rewrite_router(&original_ipc, &locator)?;
    let ipc = out.join("shell-ipc");
    fs::write(&ipc, &modified_ipc)?;
    fs::set_permissions(&ipc, fs::Permissions::from_mode(0o700))?;
    let action = out.join("desktop-action");
    let modified_action = action_text.replace(ipc_path, &path(&ipc));
    ensure(
        modified_action.replace(&path(&ipc), ipc_path) == action_text,
        "Action transformation not reversible",
    )?;
    fs::write(&action, &modified_action)?;
    fs::set_permissions(&action, fs::Permissions::from_mode(0o700))?;
    save(
        &out.join("routing-manifest.json"),
        &json!({"action":action_path,"originalRouter":ipc_path,"systemctl":systemctl,
        "privateLocator":locator,"originalSha256":hash(original_ipc.as_bytes()),
            "modifiedSha256":hash(modified_ipc.as_bytes()),"actionDispatchPreserved":true}),
    )?;
    Ok((pidfile, action))
}
pub(super) fn compositor(ctx: &mut Context, out: &Path, action: &Path) -> Result<PathBuf> {
    let binds = [
        ("Mod4+Tab", "app-switcher"),
        ("Mod4+Shift+Tab", "app-switcher-reverse"),
        ("--release Super_L", "app-switcher-commit"),
        ("--release Super_R", "app-switcher-commit"),
        ("Mod4+grave", "window-next"),
        ("Mod4+Shift+grave", "window-previous"),
    ];
    let mut config="output HEADLESS-1 resolution 1280x900\nseat seat0 fallback true\nxwayland \
        disable\nfocus_follows_mouse no\nfor_window [all] floating enable\n".to_owned();
    for (key, command) in binds {
        config.push_str(&format!(
            "bindsym {key} exec {} {command}\n",
            action.display()
        ));
    }
    if ctx.opt.scenario == "layout" {
        config.push_str(&format!("input * xkb_layout us\nbindsym Control+plus exec touch {}\nbindsym \
            Control+Shift+equal exec touch {}\n",out.join("unexpected-shortcut-action").display(),
            out.join("unexpected-shortcut-action").display()));
        crate::layout::registry(ctx, false)?;
    }
    let swayconf = out.join("sway.conf");
    fs::write(&swayconf, config)?;
    let sway = ctx.opt.sway.clone();
    let config_path = path(&swayconf);
    let mut arguments = vec!["--unsupported-gpu", "-c", config_path.as_str()];
    if ctx.opt.scenario == "layout" && ctx.opt.effects {
        arguments.insert(1, "-d");
    }
    ctx.launch(&sway, &arguments, "sway.log")?;
    sockets(ctx)?;
    Ok(swayconf)
}
pub(super) fn launch(ctx: &mut Context, source: &Path, pidfile: &Path) -> Result<u32> {
    ctx.launch(
        Path::new("swaymsg"),
        &["-m", "-r", "-t", "subscribe", "[\"window\"]"],
        "native-events.jsonl",
    )?;
    ctx.launch(
        &ctx.opt.wtype.clone(),
        &["-s", "60000"],
        "keyboard-seat.log",
    )?;
    let shell_index = ctx.launch(
        Path::new("quickshell"),
        &["-p", &path(&source)],
        "shell.log",
    )?;
    let shell = ctx.procs[shell_index].0.id();
    fs::write(&pidfile, shell.to_string())?;
    Ok(shell)
}
fn locator(ctx: &Context, out: &Path) -> Result<(PathBuf, PathBuf)> {
    let pidfile = out.join("service.pid");
    let locator = out.join("systemctl-private");
    fs::write(
        &locator,
        format!(
            "#!{}\ndef --wrapped main [...args: string] {{ exec cat {} }}\n",
            which("nu", &ctx.vars)?.display(),
            pidfile.display()
        ),
    )?;
    fs::set_permissions(&locator, fs::Permissions::from_mode(0o700))?;
    Ok((pidfile, locator))
}
fn sockets(ctx: &mut Context) -> Result<()> {
    let runtime = ctx.root.0.clone();
    ctx.vars.insert(
        "SWAYSOCK".into(),
        path(&wait("compositor socket", || {
            first(&runtime, "sway-ipc", ".lock")
        })?),
    );
    ctx.vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("Wayland display", || {
            Ok(first(&runtime, "wayland-", ".lock")?
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned()))
        })?,
    );
    Ok(())
}
fn rewrite_router(original_ipc: &str, locator: &Path) -> Result<(String, String)> {
    ensure(
        original_ipc.matches("--systemctl ").count() == 1,
        "Installed router seam changed",
    )?;
    let systemctl = Regex::new(r"--systemctl (/nix/store/[^ ]+/bin/systemctl)")?
        .captures(&original_ipc)
        .ok_or("Pinned systemctl missing")?[1]
        .to_owned();
    let modified_ipc = original_ipc.replacen(&systemctl, &path(&locator), 1);
    ensure(
        modified_ipc.replacen(&path(&locator), &systemctl, 1) == original_ipc,
        "Router transformation not reversible",
    )?;
    Ok((systemctl, modified_ipc))
}
