//! Native lock shielding owns input even while projection metadata keeps logical scope.
use super::*;
use std::io::Write;
use std::path::{Path, PathBuf};
pub(super) fn pinned(f: &Fixture, name: &str) -> Result<PathBuf> {
    let path = std::env::split_paths(std::ffi::OsStr::new(f.vars.get("PATH").ok_or("PATH")?))
        .map(|p| p.join(name))
        .find(|p| p.is_file())
        .ok_or("Pinned input/lock helper missing")?
        .canonicalize()?;
    require(
        path.starts_with("/nix/store"),
        "Immutable input/lock helper required",
    )?;
    Ok(path)
}
pub(super) fn pointer(
    f: &mut Fixture,
    process: usize,
    log: &Path,
    serial: u32,
    command: &str,
) -> Result<()> {
    let transcript = format!("{command}a {serial}\n");
    save(
        &f.options
            .output
            .join(format!("lock-pointer-command-{serial}.json")),
        &json!({"command":transcript,"before":f.tree()?}),
    )?;
    let input = f.processes[process]
        .0
        .stdin
        .as_mut()
        .ok_or("Pointer stdin")?;
    input.write_all(transcript.as_bytes())?;
    input.flush()?;
    wait_true(
        "actual pointer processing roundtrip acknowledgement",
        || {
            let bytes = fs::read(log)?;
            require(bytes.len() < 4096, "Pointer acknowledgement log bound")?;
            Ok(std::str::from_utf8(&bytes)?
                .lines()
                .any(|line| line == format!("ack {serial}")))
        },
    )
}
fn locked(f: &Fixture) -> Result<bool> {
    let version: Value = serde_json::from_str(&f.call("swaymsg", &["-t", "get_version", "-r"])?)?;
    require(
        version["lumen_session_lock"]["available"] == true,
        "Native lock state unavailable",
    )?;
    version["lumen_session_lock"]["locked"]
        .as_bool()
        .ok_or("Invalid native lock state".into())
}
pub(super) fn run(f: &mut Fixture, id: u64, folder: &Path) -> Result<()> {
    let (driver, log, process) = shield::launch_pointer(f)?;
    shield::click_projected(f, id, process, &log, folder)?;
    let source = shield::focus_source(f, id)?;
    let (locker, lock_process) = shield::lock_session(f)?;
    let (before, seats_before) = shield::reject_mutations(f, id, source)?;
    let (pending, watcher) = shield::defer_assignment(f, id)?;
    let seats_after = shield::shield_click(
        f,
        LockProcess { process, log: &log },
        &before,
        &seats_before,
        folder,
    )?;
    shield::verify_focus(f, &seats_after)?;
    surface::unlock(f, lock_process, pending, watcher, source)?;
    exercise_surface(
        f,
        LockProcess { process, log: &log },
        folder,
        (source, id),
        watcher,
    )?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":8,"driver":driver,"locker":locker,"final":f.tree()?,"scope":"Real lock protocol \
            acknowledgement and native lock fact; real pointer roundtrip barriers; projected GTK gets pre/post unlock \
            presses, no locked or delayed press; native focus shielding preserved. Metadata remains logical placement \
            rather than claiming lock visibility."}),
    )?;
    Ok(())
}
#[path = "projection_lock/shield.rs"]
mod shield;
#[path = "projection_lock/surface.rs"]
mod surface;

fn exercise_surface(
    f: &mut Fixture,
    LockProcess { process, log }: LockProcess<'_>,
    folder: &std::path::Path,
    (source, id): (u64, u64),
    watcher: usize,
) -> Result<()> {
    surface::resume_input(f, process, log, folder)?;

    let surface_process = surface::start(f, source)?;

    surface::press(f, process, log, folder)?;

    surface::capture(f)?;

    surface::release(f, surface_process, source)?;

    surface::verify(f, id, LockProcess { process, log }, folder, watcher)?;

    Ok(())
}

struct LockProcess<'a> {
    process: usize,
    log: &'a std::path::Path,
}
