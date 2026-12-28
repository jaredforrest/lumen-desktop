use super::*;

pub(super) fn rows(path: &Path) -> Result<Vec<Value>> {
    let bytes = fs::read(path)?;
    require(bytes.len() < 65536, "Protocol log exceeds bound")?;
    std::str::from_utf8(&bytes)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}
pub(super) fn launch(f: &mut Fixture, fixed: bool, label: &str) -> Result<(usize, u64, PathBuf)> {
    let program = std::env::split_paths(std::ffi::OsStr::new(f.vars.get("PATH").ok_or("PATH")?))
        .map(|p| p.join("lumen-projection-protocol-client"))
        .find(|p| p.is_file())
        .ok_or("Pinned protocol client missing")?
        .canonicalize()?;
    require(
        program.starts_with("/nix/store"),
        "Immutable protocol client required",
    )?;
    let log = f.options.output.join(format!("{label}.log"));
    let process = f.launch_input_args(
        &program,
        if fixed { &["fixed"] } else { &[] },
        log.file_name()
            .and_then(|p| p.to_str())
            .ok_or("Protocol log name")?,
    )?;
    let pid = f.processes[process].0.id();
    let id = wait("actual owned protocol native view", || {
        let ready = rows(&log)?.iter().any(|r| r["ready"] == true);
        let node = nodes(f)?
            .into_iter()
            .find(|n| n["pid"] == pid && n["name"] == "Projection protocol 0");
        Ok(ready
            .then_some(node)
            .flatten()
            .and_then(|n| n["id"].as_u64()))
    })?;
    Ok((process, id, log))
}
pub(super) fn send(
    f: &mut Fixture,
    process: usize,
    log: &Path,
    command: &str,
    label: &str,
) -> Result<()> {
    let prior = rows(log)?.iter().filter(|r| r["ack"] == command).count();
    let before = f.tree()?;
    let input = f.processes[process]
        .0
        .stdin
        .as_mut()
        .ok_or("Owned protocol stdin")?;
    writeln!(input, "{command}")?;
    input.flush()?;
    wait_true("real client roundtrip acknowledgement", || {
        let transcript = rows(log)?;
        save(
            &f.options.output.join(format!("protocol-{label}.json")),
            &json!({"command":command,"before":before,"after":f.tree()?,"transcript":transcript}),
        )?;
        Ok(transcript.iter().filter(|r| r["ack"] == command).count() > prior)
    })
}
pub(super) fn unchanged(
    f: &mut Fixture,
    p: usize,
    log: &Path,
    command: &str,
    label: &str,
) -> Result<()> {
    let before = f.tree()?;
    send(f, p, log, command, label)?;
    let after = f.tree()?;
    save(
        &f.options.output.join(format!("unchanged-{label}.json")),
        &json!({"before":before,"after":after}),
    )?;
    require(
        before == after,
        format!("Fullscreen refusal changed native tree: {label}"),
    )
}
