use super::*;
mod actions;
pub(super) use actions::*;
mod behavior;
pub(super) use behavior::*;
impl Provider {
    pub(super) fn start(binary: &Path, root: &Path) -> Result<Self> {
        let ready = root.join("ready");
        let log = root.join("provider.log");
        let stream = File::create(&log)?;
        let mut child = Command::new(binary)
            .arg("--ready")
            .arg(&ready)
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready.exists() {
            if let Some(status) = child.try_wait()? {
                return Err(fail(format!(
                    "Permission provider exited early: {status}: {}",
                    fs::read_to_string(&log)?
                )));
            }
            if Instant::now() >= deadline {
                child.kill()?;
                child.wait()?;
                return Err(fail("Permission provider did not become ready"));
            }
            thread::sleep(Duration::from_millis(30));
        }
        Ok(Self { child, log })
    }
    fn terminate(&mut self) -> Result<()> {
        if self.child.try_wait()?.is_none() {
            // SAFETY: the provider guard owns the spawned child. Until wait
            // reaps it, the kernel cannot reuse its PID for another process.
            unsafe {
                libc::kill(self.child.id() as i32, libc::SIGTERM);
            }
        }
        self.child.wait()?;
        Ok(())
    }
    pub(super) fn stop(&mut self) -> Result<()> {
        self.terminate()?;
        require(
            fs::read_to_string(&self.log)?.is_empty(),
            "Permission provider wrote diagnostics",
        )?;
        Ok(())
    }
}
impl Drop for Provider {
    fn drop(&mut self) {
        let _ = self.terminate();
    }
}

pub(super) fn client_raw(binary: &Path, request: &Value) -> Result<String> {
    let mut child = Command::new("timeout")
        .arg("10s")
        .arg(binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("Missing permission client stdin")?
        .write_all(format!("{request}\n").as_bytes())?;
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err(fail(format!(
            "Permission client failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )));
    }
    Ok(String::from_utf8(result.stdout)?)
}
pub(super) fn client(binary: &Path, request: &Value) -> Result<Value> {
    Ok(serde_json::from_str(&client_raw(binary, request)?)?)
}
pub(super) fn snapshot(binary: &Path) -> Result<Value> {
    client(binary, &json!({"action":"list"}))
}
pub(super) fn row<'a>(state: &'a Value, capability: &str, app: &str) -> Result<&'a Value> {
    state["rows"]
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|item| item["capability"] == capability && item["appId"] == app)
        })
        .ok_or_else(|| fail(format!("Missing {capability} row for {app}")))
}
pub(super) fn action(binary: &Path, item: &Value, kind: &str, confirmed: bool) -> Result<Value> {
    client(
        binary,
        &json!({"action":kind,"id":item["id"],"revision":item["revision"],"confirmed":confirmed}),
    )
}
pub(super) fn contains(value: &Value, text: &str) -> bool {
    value.as_str().is_some_and(|value| value.contains(text))
}

pub(super) fn run_outer(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let root = private.path();
    let config = root.join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><auth>EXTERNAL</auth><policy \
                context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow \
                own=\"*\"/></policy></busconfig>",
            root.display()
        ),
    )?;
    let mut launch = Command::new("timeout");
    launch
        .arg("35s")
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?);
    launch
        .arg("--inner")
        .arg("--provider")
        .arg(&options.provider)
        .arg("--client")
        .arg(&options.client)
        .env_clear()
        .envs(private_environment(root));
    let output = launch.output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "Private portal protocol failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    print!("{}", String::from_utf8_lossy(&output.stdout));
    Ok(())
}
