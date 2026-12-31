use super::*;

pub(super) fn start(ctx: &mut Context, out: &Path) -> Result<(PathBuf, PathBuf)> {
    let (service_pid, quickshell, binding) = binding(ctx, &out)?;
    let config = out.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1000x700\nseat seat0 fallback true\nbindsym Mod4+Tab exec {binding} \
                next\nbindsym --release Super_L exec {binding} commit\nbindsym --release Super_R exec {binding} \
                commit\n"
        ),
    )?;
    let sway = ctx.opt.sway.clone();
    ctx.launch(
        &sway,
        &["--unsupported-gpu", "-c", &path(&config)],
        "sway.log",
    )?;
    let runtime = ctx.root.0.clone();
    ctx.vars.insert(
        "SWAYSOCK".into(),
        path(&wait("compositor socket", || {
            first(&runtime, "sway-ipc.", ".lock")
        })?),
    );
    ctx.vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("Wayland display", || {
            Ok(first(&runtime, "wayland-", ".lock")?
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned()))
        })?,
    );
    Ok((service_pid, quickshell))
}
fn binding(ctx: &Context, out: &Path) -> Result<(PathBuf, PathBuf, String)> {
    let service_pid = out.join("service.pid");
    let service_control = out.join("systemctl-fixture");
    fs::write(
        &service_control,
        format!(
            "#!{}\ndef --wrapped main [...args: string] {{ exec cat {} }}\n",
            which("nu", &ctx.vars)?.display(),
            service_pid.display()
        ),
    )?;
    fs::set_permissions(&service_control, fs::Permissions::from_mode(0o700))?;
    let ipc_bin = if let Some(program) = ctx.vars.get("LUMEN_SHELL_IPC_BIN") {
        PathBuf::from(program)
    } else {
        which("lumen-shell-ipc", &ctx.vars)?
    };
    let quickshell = which("quickshell", &ctx.vars)?;
    let binding = format!(
        "{} --systemctl {} --quickshell {} -- call fixture step",
        ipc_bin.display(),
        service_control.display(),
        quickshell.display()
    );
    Ok((service_pid, quickshell, binding))
}
