fn ready(fd: i32) -> Result<()> {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: poll receives one initialized pollfd, exclusively borrowed for this synchronous call.
    let result = unsafe { libc::poll(&mut poll, 1, 3000) };
    if result <= 0 {
        return Err(fail(
            "Stable private keyboard did not acknowledge exact command",
        ));
    }
    Ok(())
}
pub struct PhysicalKeyboard {
    process: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    sequence: u64,
    modifiers: u32,
}
impl PhysicalKeyboard {
    pub fn start(
        binary: &Path,
        environment: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        let mut command = Command::new(binary);
        let logfile = File::create(log)?;
        command
            .env_clear()
            .envs(environment)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(logfile));
        // SAFETY: The post-fork hook captures nothing and only calls async-signal-safe
        // setsid, reading errno directly on failure. No locks or allocation are needed.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut process = command.spawn()?;
        let stdin = process.stdin.take().ok_or("keyboard stdin")?;
        let stdout = process.stdout.take().ok_or("keyboard stdout")?;
        let mut keyboard = Self {
            process,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            sequence: 0,
            modifiers: 0,
        };
        let line = keyboard.read_line()?;
        if line.trim() != "ready" {
            return Err(fail("Stable private keyboard did not become ready"));
        }
        Ok(keyboard)
    }
    fn read_line(&mut self) -> Result<String> {
        ready(self.stdout.get_ref().as_raw_fd())?;
        let mut line = String::new();
        self.stdout.read_line(&mut line)?;
        Ok(line)
    }
    pub fn send(&mut self, operation: &str, value: u32, state: u32) -> Result<()> {
        self.sequence += 1;
        let sequence = self.sequence;
        writeln!(
            self.stdin.as_mut().ok_or("keyboard closed")?,
            "{operation} {sequence} {value} {state}"
        )?;
        self.stdin.as_mut().unwrap().flush()?;
        if self.read_line()?.trim() != format!("ack {sequence}") {
            return Err(fail(
                "Stable private keyboard did not acknowledge exact command",
            ));
        }
        Ok(())
    }
    pub fn type_text(&mut self, value: &str) -> Result<()> {
        for (operation, code, state) in text_events(value)? {
            self.send(operation, code, state)?;
        }
        Ok(())
    }
    pub fn key(&mut self, values: &[&str]) -> Result<()> {
        if values.len() == 1 {
            return self.type_text(values[0]);
        }
        let mut chunks = values.chunks_exact(2);
        for item in &mut chunks {
            match item[0] {
                "-M" | "-m" => {
                    let bit = modifier(item[1]).ok_or("Unsupported modifier")?;
                    if item[0] == "-M" {
                        self.modifiers |= bit;
                    } else {
                        self.modifiers &= !bit;
                    }
                    self.send("m", self.modifiers, 0)?;
                }
                "-k" => {
                    let code = special(item[1])
                        .or_else(|| {
                            item[1]
                                .chars()
                                .next()
                                .filter(|_| item[1].chars().count() == 1)
                                .and_then(plain)
                        })
                        .ok_or("Unsupported named physical key")?;
                    self.send("k", code, 1)?;
                    self.send("k", code, 0)?;
                }
                _ => return Err(fail("Unsupported structured keyboard operation")),
            }
        }
        if !chunks.remainder().is_empty() {
            return Err(fail("Incomplete keyboard operation"));
        }
        std::thread::sleep(Duration::from_millis(120));
        Ok(())
    }
    pub fn close(&mut self) -> Result<()> {
        self.stdin.take();
        let end = Instant::now() + Duration::from_secs(3);
        while self.process.try_wait()?.is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.process.try_wait()?.is_none() {
            let group = libc::pid_t::try_from(self.process.id())?;
            if group <= 1 {
                return Err(fail("Invalid keyboard process group"));
            }
            // SAFETY: setsid succeeded before exec and try_wait confirmed the leader
            // is unreaped. The positive group therefore identifies this fixture.
            if unsafe { libc::killpg(group, libc::SIGKILL) } != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            let _ = self.process.wait();
        }
        Ok(())
    }
}
impl Drop for PhysicalKeyboard {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
