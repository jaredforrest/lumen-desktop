use super::*;
impl Provider {
    pub(super) fn start(writer: &Path, out: &Path, index: usize, app: &str) -> Result<Self> {
        let child = Command::new(writer)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(out.join(format!("provider-{index}.log")))?)
            .process_group(0)
            .spawn()?;
        let mut result = Self {
            tool: if app == "sheet" {
                "execute_command"
            } else {
                "run_command"
            },
            child,
            serial: 0,
            index,
            facts: Vec::new(),
            closed: false,
        };
        result.initialize()?;
        Ok(result)
    }

    pub(super) fn close(&mut self) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        self.child.stdin.take();
        let status = match self.child.wait_timeout(Duration::from_secs(3))? {
            Some(status) => status,
            None => {
                unsafe {
                    libc::kill(-(self.child.id() as i32), libc::SIGKILL);
                };
                self.child.wait()?;
                self.closed = true;
                return Err(error("Provider did not close within deadline"));
            }
        };
        self.child.stdout.take();
        self.closed = true;
        ensure(status.success(), "Provider failed during close")
    }
}
impl Drop for Provider {
    fn drop(&mut self) {
        if !self.closed {
            self.child.stdin.take();
            unsafe {
                libc::kill(-(self.child.id() as i32), libc::SIGKILL);
            };
            let _ = self.child.wait();
        }
    }
}
