use super::*;

pub(super) struct Client {
    pub(super) child: Child,
    stdout: ChildStdout,
    buffer: Vec<u8>,
    latest: Value,
    serial: u64,
    output: PathBuf,
}
impl Client {
    pub(super) fn new(
        label: &str,
        program: &Path,
        values: &BTreeMap<String, String>,
        output: &Path,
    ) -> Result<Self> {
        let file = File::create(output.join(format!("{label}.log")))?;
        let mut child = Command::new(program)
            .arg(label)
            .env_clear()
            .envs(values)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        let stdout = child.stdout.take().ok_or("X11 client stdout missing")?;
        let mut client = Self {
            child,
            stdout,
            buffer: Vec::new(),
            latest: Value::Null,
            serial: 0,
            output: output.to_path_buf(),
        };
        let pid = client.child.id() as i64;
        client.wait_state("initial X11 client state", |state| {
            state["pid"].as_i64() == Some(pid)
        })?;
        Ok(client)
    }
    pub(super) fn pump(&mut self, timeout: Duration) -> Result<bool> {
        let milliseconds = timeout.as_millis().min(i32::MAX as u128) as i32;
        let mut descriptor = libc::pollfd {
            fd: self.stdout.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut descriptor, 1, milliseconds) };
        if ready < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if ready == 0 {
            return Ok(false);
        }
        let mut chunk = [0u8; 65_536];
        let size = self.stdout.read(&mut chunk)?;
        require(size > 0, "Owned X11 client exited before acknowledgement")?;
        self.buffer.extend_from_slice(&chunk[..size]);
        while let Some(index) = self.buffer.iter().position(|byte| *byte == b'\n') {
            let line = self.buffer.drain(..=index).collect::<Vec<_>>();
            self.latest = serde_json::from_slice(&line[..line.len() - 1])?;
            fs::write(
                self.output
                    .join(format!("{}-client-state.json", self.child.id())),
                serde_json::to_vec_pretty(&self.latest)?,
            )?;
        }
        Ok(true)
    }
    pub(super) fn drain(&mut self) -> Result<()> {
        while self.pump(Duration::ZERO)? {}
        Ok(())
    }
    pub(super) fn wait_state(
        &mut self,
        label: &str,
        predicate: impl Fn(&Value) -> bool,
    ) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if predicate(&self.latest) {
                return Ok(());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(fail(format!("X11 client timed out waiting for {label}")));
            }
            self.pump(remaining)?;
        }
    }
    pub(super) fn state(&mut self) -> Result<Value> {
        self.drain()?;
        require(!self.latest.is_null(), "X11 client has no state")?;
        Ok(self.latest.clone())
    }
    pub(super) fn command(&mut self, action: &str, index: usize, value: i64) -> Result<()> {
        self.serial += 1;
        let input = self
            .child
            .stdin
            .as_mut()
            .ok_or("X11 client stdin missing")?;
        writeln!(input, "{action} {index} {value}")?;
        input.flush()?;
        let serial = self.serial;
        self.wait_state(&format!("{action} serial {serial}"), |state| {
            state["serial"]
                .as_u64()
                .is_some_and(|value| value >= serial)
        })
    }
    pub(super) fn xid(&mut self, index: usize) -> Result<i64> {
        i(
            self.state()?["windows"]
                .get(index)
                .ok_or("X11 window state missing")?,
            "id",
        )
    }
    pub(super) fn key_count(&mut self, index: usize) -> Result<i64> {
        i(
            self.state()?["windows"]
                .get(index)
                .ok_or("X11 window state missing")?,
            "keys",
        )
    }
    pub(super) fn wait_exit(&mut self, seconds: u64) -> Result<std::process::ExitStatus> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(fail("X11 client did not exit"));
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.child.id() as i32, libc::SIGTERM);
            }
            let _ = self.child.wait();
        }
    }
}
