use super::*;

impl Fixture {
    pub(super) fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut c = Command::new(program);
        c.args(args).env_clear().envs(&self.env);
        c
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let out = self.command(program, args).output()?;
        ensure(
            out.status.success(),
            format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            ),
        )?;
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        log: &str,
        pipe: bool,
    ) -> Result<usize> {
        let file = File::create(self.opt.output.join(log))?;
        let mut c = self.command(program, args);
        c.stdout(file.try_clone()?).stderr(file);
        if pipe {
            c.stdin(Stdio::piped());
        }
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        self.processes.push(Managed(c.spawn()?));
        Ok(self.processes.len() - 1)
    }
    pub(super) fn raw(&self, command: &str) -> Result<Value> {
        let out = self.command("swaymsg", &["-r", command]).output()?;
        ensure(
            [Some(0), Some(2)].contains(&out.status.code()),
            format!("Sway IPC failed: {}", String::from_utf8_lossy(&out.stderr)),
        )?;
        Ok(serde_json::from_slice(&out.stdout)?)
    }
    pub(super) fn ipc(&self, command: &str) -> Result<Value> {
        let result = self.raw(command)?;
        ensure(
            result
                .as_array()
                .is_some_and(|rows| rows.iter().all(|r| r["success"] == true)),
            format!("Sway IPC rejected {command}: {result}"),
        )?;
        Ok(result)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn find(&self, pred: impl Fn(&Value) -> bool) -> Result<Option<Value>> {
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all.into_iter().find(|n| pred(n)).cloned())
    }
    pub(super) fn subject(&self) -> Result<Option<Value>> {
        self.find(|n| n["app_id"] == "org.quickshell" && n["name"] == "Preferred Zoom Fixture")
    }
    pub(super) fn node(&self) -> Result<Value> {
        self.subject()?.ok_or_else(|| fail("Subject missing"))
    }
    pub(super) fn invoke(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut cmd = vec![
            "-p",
            string_path(&self.qml)?,
            "ipc",
            "call",
            "zoomFixture",
            method,
        ];
        cmd.extend(args);
        self.call("quickshell", &cmd)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.invoke("state", &[])?)?)
    }
    pub(super) fn saved(node: &Value) -> Value {
        json!({"rect":node["rect"],"window_rect":node["window_rect"],"deco_rect":node["deco_rect"]})
    }
    pub(super) fn client(node: &Value) -> (i64, i64) {
        (
            node["window_rect"]["width"].as_i64().unwrap_or(0),
            node["window_rect"]["height"].as_i64().unwrap_or(0),
        )
    }
    pub(super) fn agreement(&self) -> Result<bool> {
        let state = self.state()?;
        Ok((integer(&state["width"])?, integer(&state["height"])?) == Self::client(&self.node()?))
    }
    pub(super) fn action(&self, name: &str) -> Result<Value> {
        let result = self.ipc(&format!("{}lumen_window {name}", self.identity))?;
        if name != "minimize" {
            wait(
                &format!("client/native size agreement after {name}"),
                || Ok(self.agreement()?.then_some(())),
            )?;
        }
        Ok(result)
    }
    pub(super) fn reset(&self) -> Result<Value> {
        if self.node()?["lumen_state"]["filled"] == true {
            self.action("restore")?;
        }
        self.ipc(&format!(
            "{}resize set 460 px 340 px, move absolute position 180 px 180 px",
            self.identity
        ))?;
        wait("reset placement", || {
            let n = self.node()?;
            Ok((n["rect"]["x"] == 180 && n["rect"]["width"] == 460).then_some(()))
        })?;
        Ok(Self::saved(&self.node()?))
    }
    pub(super) fn record(&mut self, v: Value) {
        self.records.push(v)
    }
}

impl Fixture {
    pub(super) fn register(&self, title: &str) -> Result<Value> {
        self.invoke("register", &[&self.cid.to_string(), title])?;
        wait("captured owner helper response", || {
            let state = self.state()?;
            let response = state["response"].as_str().unwrap_or("");
            Ok((!response.is_empty() && state["busy"] == false)
                .then(|| serde_json::from_str(response))
                .transpose()?)
        })
    }
    pub(super) fn foreign(&self) -> Result<Option<Value>> {
        self.find(|n| n["app_id"] == "foreign-zoom-fixture")
    }
    pub(super) fn resize_subject(&self) -> Result<Option<Value>> {
        let pid = self.owner_pid;
        self.find(|n| n["name"] == "Client Resize Fixture" && n["pid"] == pid)
    }
    pub(super) fn pointer_events(&mut self, events: &[&str]) -> Result<()> {
        let index = self.pointer_index.ok_or("Pointer not started")?;
        let input = self.processes[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Pointer stdin closed")?;
        for event in events {
            writeln!(input, "{event}")?;
        }
        input.flush()?;
        Ok(())
    }
}
