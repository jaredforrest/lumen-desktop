use super::*;

pub(super) struct Managed(Child);
impl Managed {
    pub(super) fn launch(
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        let file = File::create(log)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(values)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        Ok(Self(child))
    }
    pub(super) fn terminate(&mut self) -> Result<()> {
        if self.0.try_wait()?.is_none() {
            unsafe {
                libc::kill(self.0.id() as i32, libc::SIGTERM);
            }
        }
        Ok(())
    }
    pub(super) fn wait(&mut self, seconds: u64) -> Result<std::process::ExitStatus> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                return Err(fail("Managed child did not exit"));
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(3);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() >= deadline {
                    unsafe {
                        libc::killpg(self.0.id() as i32, libc::SIGKILL);
                    }
                    let _ = self.0.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

pub(super) struct Keyboard {
    child: Child,
    stdout: BufReader<ChildStdout>,
    serial: u64,
}
impl Keyboard {
    pub(super) fn new(
        program: &Path,
        values: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        let file = File::create(log)?;
        let mut child = Command::new(program)
            .env_clear()
            .envs(values)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        let stdout = BufReader::new(child.stdout.take().ok_or("Keyboard stdout missing")?);
        let mut keyboard = Self {
            child,
            stdout,
            serial: 0,
        };
        let mut ready = String::new();
        keyboard.stdout.read_line(&mut ready)?;
        require(
            ready.trim() == "ready",
            format!("Private keyboard did not become ready: {ready}"),
        )?;
        Ok(keyboard)
    }
    pub(super) fn send(&mut self, operation: &str, value: i32, state: i32) -> Result<()> {
        self.serial += 1;
        let input = self.child.stdin.as_mut().ok_or("Keyboard stdin missing")?;
        writeln!(input, "{operation} {} {value} {state}", self.serial)?;
        input.flush()?;
        let mut reply = String::new();
        self.stdout.read_line(&mut reply)?;
        require(
            reply.trim() == format!("ack {}", self.serial),
            format!(
                "Keyboard command {} was not acknowledged: {reply}",
                self.serial
            ),
        )
    }
    pub(super) fn type_a(&mut self) -> Result<()> {
        self.send("m", 0, 0)?;
        self.send("k", 30, 1)?;
        self.send("k", 30, 0)?;
        self.send("m", 0, 0)
    }
}
impl Drop for Keyboard {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.child.id() as i32, libc::SIGTERM);
            }
            let _ = self.child.wait();
        }
    }
}
