use super::*;
pub(super) struct Context {
    pub(super) opt: Options,
    pub(super) root: Private,
    pub(super) repo: PathBuf,
    pub(super) vars: BTreeMap<String, String>,
    pub(super) swaymsg: PathBuf,
    pub(super) qml: PathBuf,
    pub(super) children: Vec<ChildProcess>,
    pub(super) pointer: Option<usize>,
    pub(super) held: bool,
    pub(super) position: (f64, f64),
    pub(super) original_socket: Option<String>,
}
impl Drop for Context {
    fn drop(&mut self) {
        while let Some(mut child) = self.children.pop() {
            let _ = child.stop(libc::SIGTERM);
        }
    }
}
impl Context {
    pub(super) fn launch(
        &mut self,
        command: &str,
        args: &[&str],
        log: &str,
        piped: bool,
    ) -> Result<usize> {
        let file = File::create(self.opt.output.join(log))?;
        let mut process = Command::new(command);
        process
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .stdin(if piped { Stdio::piped() } else { Stdio::null() })
            .stdout(file.try_clone()?)
            .stderr(file)
            .process_group(0);
        self.children.push(ChildProcess(process.spawn()?));
        Ok(self.children.len() - 1)
    }
    pub(super) fn call(&self, command: &str, args: &[&str]) -> Result<String> {
        let result = Command::new(command)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        need(
            result.status.success(),
            format!(
                "{command} {args:?}: {}",
                String::from_utf8_lossy(&result.stderr)
            ),
        )?;
        Ok(String::from_utf8(result.stdout)?.trim().into())
    }
    pub(super) fn input(&self, command: &str, input: &Value) -> Result<Value> {
        let mut process = Command::new(command)
            .env_clear()
            .envs(&self.vars)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        process
            .stdin
            .take()
            .ok_or("Missing stdin")?
            .write_all(serde_json::to_string(input)?.as_bytes())?;
        let result = process.wait_with_output()?;
        need(
            result.status.success(),
            format!("{command}: {}", String::from_utf8_lossy(&result.stderr)),
        )?;
        Ok(serde_json::from_slice(&result.stdout)?)
    }
    pub(super) fn sway(&self, args: &[&str]) -> Result<Value> {
        let mut all = vec!["-r"];
        all.extend_from_slice(args);
        Ok(serde_json::from_str(
            &self.call(&path(&self.swaymsg), &all)?,
        )?)
    }
    pub(super) fn checked(&self, command: &str) -> Result<()> {
        let result = self.sway(&[command])?;
        need(
            result
                .as_array()
                .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|r| r["success"] == true)),
            format!("Sway command failed: {command}: {result}"),
        )
    }
    pub(super) fn tree(&self) -> Result<Value> {
        self.sway(&["-t", "get_tree"])
    }
    pub(super) fn native(&self, app: &str) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, |node| node["app_id"] == app))
    }
    pub(super) fn app(&self, app: &str) -> Result<Vec<Value>> {
        Ok(members(&self.tree()?, |node| node["app_id"] == app))
    }
    pub(super) fn find(&self, id: &Value) -> Result<Option<Value>> {
        Ok(find_node(&self.tree()?, |node| node["id"] == *id))
    }
    pub(super) fn request(&self, action: &str, values: Value) -> Result<Value> {
        let mut command = json!({"action":action});
        let map = command.as_object_mut().ok_or("Request object")?;
        for (key, value) in values.as_object().ok_or("Request values")? {
            map.insert(key.clone(), value.clone());
        }
        self.input("lumen-window-overview", &command)
    }
    pub(super) fn status(&self) -> Result<Value> {
        let result = self.request("status", json!({}))?;
        need(
            result.get("error").is_none(),
            format!("Overview status error: {result}"),
        )?;
        Ok(result)
    }
    pub(super) fn mutate(&self, action: &str, mut values: Value) -> Result<Value> {
        let state = self.status()?;
        values["revision"] = state["revision"].clone();
        values["sessionEpoch"] = state["sessionEpoch"].clone();
        let result = self.request(action, values)?;
        need(
            result.get("error").is_none(),
            format!("Overview mutation error: {result}"),
        )?;
        Ok(result)
    }
    pub(super) fn row(&self, id: &Value) -> Result<Value> {
        self.status()?["windows"]
            .as_array()
            .ok_or("Missing windows")?
            .iter()
            .find(|row| row["id"] == *id)
            .cloned()
            .ok_or_else(|| fail(format!("Missing window {id}")))
    }
    pub(super) fn foot(&mut self, app: &str, log: &str) -> Result<Value> {
        let before: BTreeSet<i64> = self
            .app(app)?
            .iter()
            .filter_map(|n| n["id"].as_i64())
            .collect();
        self.launch(
            "foot",
            &[&format!("--app-id={app}"), "sleep", "180"],
            &format!("{log}.log"),
            false,
        )?;
        wait("new native foot window", || {
            Ok(self
                .app(app)?
                .into_iter()
                .find(|n| n["id"].as_i64().is_some_and(|id| !before.contains(&id))))
        })
    }
}
