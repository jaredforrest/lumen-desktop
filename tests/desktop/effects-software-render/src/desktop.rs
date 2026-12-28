use super::*;

pub(super) fn launch(
    command: &mut Command,
    output: &Path,
    log: &str,
    env: &Environment,
    processes: &mut Processes,
) -> Result<()> {
    let file = File::create(output.join(log))?;
    let child = command
        .env_clear()
        .envs(env.iter())
        .stdout(file.try_clone()?)
        .stderr(file)
        .process_group(0)
        .spawn()?;
    processes.0.push(child);
    Ok(())
}
pub(super) fn call(program: &Path, args: &[&str], env: &Environment) -> Result<String> {
    let result = Command::new("timeout")
        .arg("5")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(env.iter())
        .output()?;
    if !result.status.success() {
        return Err(format!(
            "{} {:?} failed: {}",
            program.display(),
            args,
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(result.stdout)?)
}
pub(super) fn wait<T>(mut check: impl FnMut() -> Result<Option<T>>, output: &Path) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        if let Some(value) = check()? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "Software FX fixture timed out; inspect {}",
                output.display()
            )
            .into());
        }
        thread::sleep(Duration::from_millis(40));
    }
}
pub(super) fn socket(private: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    for entry in fs::read_dir(private)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(prefix)
            && (prefix != "wayland-" || !entry.file_name().to_string_lossy().ends_with(".lock"))
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}
fn nodes<'a>(node: &'a Value, result: &mut Vec<&'a Value>) {
    result.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, result);
            }
        }
    }
}
pub(super) fn window(swaymsg: &Path, env: &Environment) -> Result<Option<Value>> {
    let tree: Value = serde_json::from_str(&call(swaymsg, &["-r", "-t", "get_tree"], env)?)?;
    let mut all = Vec::new();
    nodes(&tree, &mut all);
    Ok(all
        .into_iter()
        .find(|node| node["name"] == "FX Pixel Fixture")
        .cloned())
}
pub(super) fn ipc(swaymsg: &Path, command: &str, env: &Environment) -> Result<()> {
    let rows: Value = serde_json::from_str(&call(swaymsg, &["-r", command], env)?)?;
    if !rows
        .as_array()
        .ok_or("IPC did not return rows")?
        .iter()
        .all(|row| row["success"] == true)
    {
        return Err(format!("Sway IPC failed: {rows}").into());
    }
    Ok(())
}
