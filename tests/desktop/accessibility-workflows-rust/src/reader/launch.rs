use super::*;

impl Harness {
    pub(super) fn start_orca(&mut self, orca: &std::path::Path) -> Result<(u32, Connection)> {
        let orca_pid = self.launch(
            &[
                orca.join("bin/orca").display().to_string(),
                "--speech-system=speechdispatcherfactory".into(),
                format!(
                    "--debug-file={}",
                    self.opt.output.join("orca-debug.log").display()
                ),
            ],
            "orca.log",
        )?;
        let session = self.connection(
            self.env
                .get("DBUS_SESSION_BUS_ADDRESS")
                .ok_or("session bus")?,
        )?;
        Ok((orca_pid, session))
    }
}

impl Harness {
    pub(super) fn await_listener(&mut self, orca_pid: u32, session: &Connection) -> Result<()> {
        wait("real Orca event loop", || {
            let process = self
                .processes
                .iter_mut()
                .find(|p| p.0.id() == orca_pid)
                .ok_or("Orca process")?;
            ensure(
                process.0.try_wait()?.is_none(),
                "Orca exited before readiness",
            )?;
            if !self.name_owner(session, "org.gnome.Orca1.Service")? {
                return Ok(None);
            }
            let version: String = self.rt.block_on(async {
                let proxy = Proxy::new(
                    session,
                    "org.gnome.Orca1.Service",
                    "/org/gnome/Orca1/Service",
                    "org.gnome.Orca1.Service",
                )
                .await?;
                proxy.call("GetVersion", &()).await
            })?;
            Ok((version.split_whitespace().next() == Some("51.1")).then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn launch_reader(
        &mut self,
        speech: &Value,
        fixture: &std::path::Path,
    ) -> Result<PathBuf> {
        let shell_pid = self.launch(
            &[
                "quickshell".into(),
                "-p".into(),
                fixture.display().to_string(),
            ],
            "shell.log",
        )?;
        let tree = wait("exact owned mapped window", || {
            let tree: Value = serde_json::from_str(&self.call(&[
                "swaymsg".into(),
                "-r".into(),
                "-t".into(),
                "get_tree".into(),
            ])?)?;
            let mut pending = vec![tree];
            while let Some(node) = pending.pop() {
                if node["pid"] == shell_pid
                    && node["name"] == "Reader fixture"
                    && node["rect"]["width"].as_i64().unwrap_or(0) > 0
                {
                    return Ok(Some(node));
                }
                for key in ["nodes", "floating_nodes"] {
                    if let Some(rows) = node[key].as_array() {
                        pending.extend(rows.iter().cloned())
                    }
                }
            }
            Ok(None)
        })?;
        self.call(&["swaymsg".into(), format!("[con_id={}] focus", tree["id"])])?;
        let protocol = PathBuf::from(speech["protocol"].as_str().ok_or("speech protocol")?);
        Ok(protocol)
    }
}

impl Harness {
    pub(super) fn keyboard_focus(&mut self, fixture: &std::path::Path) -> Result<()> {
        wait("actual owned window", || {
            Ok(self.reader_state(fixture)?["visible"]
                .as_bool()
                .filter(|v| *v)
                .map(|_| ()))
        })?;
        self.reader_ipc(fixture, "search")?;
        self.call(&["wtype".into(), "Sentinel".into()])?;
        wait("acknowledged physical query results", || {
            let state = self.reader_state(fixture)?;
            Ok(
                (state["query"] == "Sentinel" && state["selectionQuery"] == "Sentinel")
                    .then_some(()),
            )
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn focus_results(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<(Connection, (String, String))> {
        let a11y = self.a11y.as_ref().ok_or("AT-SPI")?.clone();
        let alpha = wait("production search result", || {
            self.find_named(&a11y, "Sentinel Alpha")
        })?;
        self.focus_ref(&alpha)?;
        wait("real reader first result speech", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel Alpha", 0)?
                .then_some(()))
        })?;
        self.call(&["wtype".into(), "-k".into(), "Tab".into()])?;
        wait("real keyboard next result speech", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel Beta", 0)?
                .then_some(()))
        })?;
        Ok((a11y, alpha))
    }
}
