use super::*;

pub(super) fn call(
    program: &Path,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<String> {
    let output = Command::new("timeout")
        .arg("5s")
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
pub(super) fn ipc(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
    method: &str,
    args: &[&str],
) -> Result<String> {
    let fixture = fixture.to_str().ok_or("Fixture path is not UTF-8")?;
    let mut parts = vec!["-p", fixture, "ipc", "call", "fixture", method];
    parts.extend_from_slice(args);
    call(qs, &parts, values)
}
pub(super) fn status(
    qs: &Path,
    fixture: &Path,
    values: &BTreeMap<String, String>,
) -> Result<Value> {
    Ok(serde_json::from_str(
        ipc(qs, fixture, values, "status", &[])?.trim(),
    )?)
}
pub(super) fn number(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("Dock {key} missing")))
}
pub(super) fn move_pointer(
    swaymsg: &Path,
    pointer: &mut Child,
    values: &BTreeMap<String, String>,
    x: i32,
    y: i32,
) -> Result<()> {
    let command = format!("seat seat0 cursor set {x} {y}");
    call(swaymsg, &[&command], values)?;
    let input = pointer
        .stdin
        .as_mut()
        .ok_or("Persistent pointer input missing")?;
    input.write_all(b"m 0.5 0.5\n")?;
    input.flush()?;
    thread::sleep(Duration::from_millis(100));
    Ok(())
}
