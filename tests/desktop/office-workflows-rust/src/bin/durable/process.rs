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
        result.rpc("initialize",json!({"protocolVersion":"2025-06-18","capabilities":{},
                    "clientInfo":{"name":"disposable-history-acceptance","version":"1"}}),META)?;
        Ok(result)
    }
    pub(super) fn command_budget(
        &mut self,
        name: &str,
        data: Value,
        expected_error: bool,
        budget: usize,
    ) -> Result<Value> {
        let result = self.rpc(
            "tools/call",
            json!({"name":self.tool,"arguments":{"command":name,"params":data}}),
            budget,
        )?;
        ensure(
            result["isError"].as_bool().unwrap_or(false) == expected_error,
            format!("Unexpected tool status: {name}"),
        )?;
        let raw = result["content"][0]["text"]
            .as_str()
            .ok_or("Missing provider text")?;
        self.facts.push(json!({"session":self.index,"command":name,"error":expected_error,
                    "responseSha256":hash(raw.as_bytes())}));
        if expected_error {
            Ok(Value::String(raw.to_owned()))
        } else {
            Ok(serde_json::from_str(raw)?)
        }
    }
    pub(super) fn cmd(&mut self, name: &str, data: Value) -> Result<Value> {
        self.command_budget(name, data, false, META)
    }
    pub(super) fn refusal(&mut self, data: Value, needle: &str) -> Result<()> {
        let result = self.command_budget("file.history", data, true, META)?;
        ensure(
            result.as_str().is_some_and(|s| s.contains(needle)),
            "Expected explicit history refusal",
        )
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
