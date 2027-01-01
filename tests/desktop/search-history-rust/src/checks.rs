use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    let (mut vars, source, entry, appearance, _search_policy) = setup(&options)?;
    let out = &options.output;
    let home = PathBuf::from(vars.get("HOME").ok_or("Private HOME missing")?);
    let history_path = home.join("state/lumen-desktop/search/queries.json");
    let _sway = compositor(&options, out, &home, &entry, &mut vars)?;
    let (_keyboard, mut pointer) = input(&options, out, &vars)?;
    let pidfile = out.join("service.pid");
    let mut shell = start_shell(1, &source, out, &vars)?;
    let first_pid = shell.0.id();
    fs::write(&pidfile, first_pid.to_string())?;
    let (mut checks, expected, mode) = records(&shell, &vars, &history_path)?;
    shell.stop()?;
    shell = start_shell(2, &source, out, &vars)?;
    let active = ActiveShell {
        shell: &shell,
        vars: &vars,
        out,
    };
    let second_pid = shell.0.id();
    replacement(active, &pidfile, second_pid, &expected, &mut checks)?;
    clear_history(
        active,
        &appearance,
        &mut pointer,
        &history_path,
        &mut checks,
    )?;
    shell.stop()?;
    shell = start_shell(3, &source, out, &vars)?;
    empty(&shell, &vars, &pidfile, &history_path)?;
    checks.push("clear survives actual shell replacement and cannot recall retired queries");
    let result = json!({"passed":true,"checks":checks,"launcher":options.launcher,"appLauncher":options.app_launcher,
            "effects":options.effects,
        "shellPids":[first_pid,second_pid,shell.0.id()],"privateHistoryMode":mode,"clipboardOffersRead":false,
            "hostServicesUsed":false});
    save_json(&out.join("result.json"), &result)?;
    println!("{}", result);
    Ok(())
}
fn compositor(
    options: &Options,
    out: &Path,
    home: &Path,
    entry: &Path,
    vars: &mut Environment,
) -> Result<Managed> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        format!(
            "output HEADLESS-1 resolution 1280x900\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
                no\ndefault_border none\nfor_window [all] floating enable\nbindsym Mod4+space exec {} >{} 2>&1\n",
            entry.display(),
            out.join("invocation.log").display()
        ),
    )?;
    let _sway = Managed::launch(
        &options.sway,
        &["--unsupported-gpu", "-c", &config.display().to_string()],
        vars,
        &out.join("sway.log"),
    )?;
    let socket = wait("compositor", || first_file(home, "sway-ipc", ""))?;
    vars.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("display", || first_file(home, "wayland-", ".lock"))?;
    vars.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Display name")?
            .to_string_lossy()
            .into(),
    );
    Ok(_sway)
}
fn input(options: &Options, out: &Path, vars: &Environment) -> Result<(Managed, Managed)> {
    let _keyboard = Managed::launch(
        &resolve("wtype", vars)?,
        &["-s", "600000"],
        vars,
        &out.join("keyboard.log"),
    )?;
    let pointer = Managed::launch_stdin(
        &options.pointer_tool,
        &["pointer", "move", "0", "0"],
        vars,
        &out.join("pointer.log"),
    )?;
    Ok((_keyboard, pointer))
}
use super::{clearing::*, queries::*, restart::*};
fn records(
    shell: &Managed,
    vars: &Environment,
    history_path: &Path,
) -> Result<(Checks, Value, u32)> {
    initial(shell, vars, history_path)?;
    dismiss(shell, vars, history_path)?;
    let mut checks =
        vec!["native installed invocation records ordinary dismissed queries with explicit policy"];
    older(shell, vars)?;
    newer(shell, vars)?;
    checks.push("actual Alt Up Down bounds retain and restore typed draft");
    let expected = draft(vars, history_path)?;
    clipboard(shell, vars, history_path, &expected)?;
    checks.push("clipboard-category query excluded without reading any clipboard offer");
    let mode = privacy(history_path)?;
    Ok((checks, expected, mode))
}
#[derive(Clone, Copy)]
struct ActiveShell<'a> {
    shell: &'a Managed,
    vars: &'a Environment,
    out: &'a Path,
}
fn replacement(
    ActiveShell { shell, vars, out }: ActiveShell<'_>,
    pidfile: &Path,
    second_pid: u32,
    expected: &Value,
    checks: &mut Checks,
) -> Result<()> {
    stale(shell, vars, out)?;
    checks.push(
        "stale captured service PID uses observed fallback without retargeting replacement shell",
    );
    restart(shell, vars, pidfile, second_pid, expected)?;
    checks.push("new service PID invocation restores persisted history after actual shell restart");
    single(shell, vars, expected)?;
    checks.push("repeated installed native invocation toggles a single search surface");
    Ok(())
}
fn clear_history(
    ActiveShell { shell, vars, out }: ActiveShell<'_>,
    appearance: &Path,
    pointer: &mut Managed,
    history_path: &Path,
    checks: &mut Checks,
) -> Result<()> {
    pending_disable(shell, vars, out)?;
    preferences(shell, vars, appearance)?;
    disabled(shell, vars, out, history_path)?;
    checks.push("observed rapid disable reenable preserves queued Clear intent while original worker is held");
    pending_clear(shell, vars, out)?;
    clear(shell, vars, pointer, history_path)?;
    retired(shell, vars, out, history_path)?;
    checks
        .push("actual settings Clear Search History rejects an in-flight earlier captured record");
    Ok(())
}
type Checks = Vec<&'static str>;
