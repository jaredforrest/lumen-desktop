use super::*;
impl Children {
    pub(super) fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let stream = File::create(log)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(values)
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .process_group(0)
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
    pub(super) fn wait(&mut self, index: usize, seconds: u64) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if self.0[index].try_wait()?.is_some() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(fail("Fixture child did not exit"));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
#[path = "../../fixture-support/group_cleanup.rs"]
mod group_cleanup;

impl Drop for Children {
    fn drop(&mut self) {
        group_cleanup::stop(&mut self.0, Duration::from_secs(3));
    }
}
pub(super) fn wait<T>(
    description: &str,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = probe()? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out waiting for {description}")));
        }
        thread::sleep(Duration::from_millis(30));
    }
}
pub(super) fn call(
    program: &str,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("5s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(values)
        .output()?;
    require(
        output.status.success(),
        &format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(serde_json::from_slice(&output.stdout)?)
}
pub(super) fn ipc(command: &str, values: &BTreeMap<String, String>) -> Result<()> {
    let reply = call("swaymsg", &["-r", command], values)?;
    require(
        reply
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
        "Sway IPC command failed",
    )
}
