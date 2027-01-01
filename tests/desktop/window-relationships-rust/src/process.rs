use super::*;
pub(super) fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut last_error = None;
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last_error = Some(error.to_string()),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Window relationships timed out waiting for {label}: {}",
                last_error.unwrap_or_default()
            )));
        }
        thread::sleep(Duration::from_millis(30));
    }
}
pub(super) fn first_file(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|row| row.ok().map(|row| row.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && !name.ends_with(suffix)
            })
        }))
}
pub(super) fn find_node(
    node: &Value,
    predicate: &impl Fn(&Value) -> bool,
    result: &mut Vec<Value>,
) {
    if predicate(node) {
        result.push(node.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            find_node(child, predicate, result);
        }
    }
}
pub(super) fn call(
    program: &Path,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<String> {
    let output = Command::new("timeout")
        .arg("4s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(values)
        .output()?;
    require(
        output.status.success(),
        format!(
            "{} {:?} failed: {}",
            program.display(),
            args,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(String::from_utf8(output.stdout)?)
}
pub(super) fn command_json(
    program: &Path,
    action: &str,
    input: &Value,
    values: &BTreeMap<String, String>,
) -> Result<Value> {
    let mut launch = Command::new("timeout");
    launch
        .arg("5s")
        .arg(program)
        .arg(action)
        .env_clear()
        .envs(values);
    launch
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = launch.spawn()?;
    child
        .stdin
        .take()
        .ok_or("State command stdin missing")?
        .write_all(input.to_string().as_bytes())?;
    let output = child.wait_with_output()?;
    require(
        output.status.success(),
        format!(
            "Desktop state {action} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(serde_json::from_slice(&output.stdout)?)
}
