use super::*;
impl Harness {
    pub fn ipc(&self, args: &[&str]) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call(
                self.o
                    .tool("sway")
                    .parent()
                    .ok_or("sway parent")?
                    .join("swaymsg"),
                args,
            )?,
        )?)
    }
    pub fn tree(&self) -> Result<Value> {
        self.ipc(&["-r", "-t", "get_tree"])
    }
    pub fn remote_command(&self, args: &[&str]) -> Result<Value> {
        let mut command = self.command(
            self.o
                .tool("sway")
                .parent()
                .ok_or("Compositor bin")?
                .join("swaymsg"),
        );
        let output = command
            .env(
                "SWAYSOCK",
                self.remote_ipc.as_ref().ok_or("Remote compositor IPC")?,
            )
            .args(args)
            .output()?;
        ensure(
            output.status.success(),
            "Independent remote compositor IPC failed",
        )?;
        Ok(serde_json::from_slice(&output.stdout)?)
    }
    pub fn semantics(&mut self) -> Result<Vec<Value>> {
        Ok(self
            .observer
            .as_mut()
            .ok_or("Accessibility unavailable")?
            .snapshot()?
            .into_iter()
            .filter(|row| row["states"]["showing"] == true)
            .collect())
    }
    pub fn target(&self) -> Result<Value> {
        self.target_named("org.lumen.RemoteTarget")
    }
    pub fn target_named(&self, name: &str) -> Result<Value> {
        let proxy = Proxy::new(&self.bus, name, "/Target", "org.lumen.RemoteTarget")?;
        let body: String = proxy.call("Status", &())?;
        Ok(serde_json::from_str(&body)?)
    }
    fn adapter(&self, request: &Value) -> Result<Value> {
        let mut process = self
            .command(self.o.tool("adapter"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        writeln!(process.stdin.take().ok_or("Adapter input")?, "{request}")?;
        let output = process.wait_with_output()?;
        ensure(output.status.success(), "Actual Rust remote adapter failed")?;
        Ok(serde_json::from_slice(&output.stdout)?)
    }
    pub fn connect(&mut self) -> Result<()> {
        let original = digest(&self.profile)?;
        let rows = self.adapter(&json!({"action":"list"}))?;
        ensure(
            rows["connections"]
                .as_array()
                .is_some_and(|rows| rows.len() == 1),
            "Expected one private profile",
        )?;
        ensure(
            original == digest(&self.profile)?,
            "Listing mutated profile",
        )?;
        let name = if self.logs.is_empty() {
            "remmina.log".into()
        } else {
            format!("remmina-reconnected-{}.log", self.logs.len())
        };
        let pid_file = self.private.join("dispatch-pid");
        let _ = fs::remove_file(&pid_file);
        self.env.insert(
            "LUMEN_REMOTE_TEST_LOG".into(),
            self.out.join(&name).display().to_string(),
        );
        self.env.insert(
            "LUMEN_REMOTE_TEST_PID".into(),
            pid_file.display().to_string(),
        );
        let result =
            self.adapter(&json!({"action":"connect","id":rows["connections"][0]["id"]}))?;
        ensure(
            result == json!({"started":true}),
            "Adapter did not start real client",
        )?;
        let pid = wait("actual adapter destination dispatch", || {
            Ok(fs::read_to_string(&pid_file)
                .ok()
                .and_then(|text| text.parse().ok()))
        })?;
        self.clients.push(pid);
        self.logs.push(name);
        wait("actual Remmina window", || {
            Ok(nodes(&self.tree()?)
                .into_iter()
                .find(|node| node["app_id"] == "org.remmina.Remmina"))
        })?;
        Ok(())
    }
    pub fn focus(&mut self, row: &Value) -> Result<()> {
        let client = nodes(&self.tree()?)
            .into_iter()
            .find(|node| node["app_id"] == "org.remmina.Remmina")
            .ok_or("Actual client absent")?;
        let id = client["id"].as_u64().ok_or("Client ID")?;
        self.ipc(&[&format!("[con_id={id}] focus")])?;
        let reference = &row["reference"];
        let reference = (
            reference[0].as_str().ok_or("AT-SPI owner")?.to_owned(),
            reference[1].as_str().ok_or("AT-SPI path")?.to_owned(),
        );
        ensure(
            self.observer
                .as_ref()
                .ok_or("Observer")?
                .focus(&reference, Duration::from_millis(500))?,
            "Protected control refused focus",
        )?;
        let seats = self.ipc(&["-r", "-t", "get_seats"])?;
        ensure(
            seats
                .as_array()
                .ok_or("Seats")?
                .iter()
                .any(|seat| seat["name"] == "seat0" && seat["focus"] == id),
            "Native seat focus not on protected client",
        )
    }
    pub fn password(&mut self, value: &str) -> Result<()> {
        let row = wait("protected credential entry", || {
            Ok(self
                .semantics()?
                .into_iter()
                .find(|row| row["role"] == "password text"))
        })?;
        self.focus(&row)?;
        let keyboard = self.keyboard.as_mut().ok_or("Keyboard")?;
        keyboard.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        keyboard.type_text(value)?;
        keyboard.key(&["-k", "Return"])?;
        Ok(())
    }
}
