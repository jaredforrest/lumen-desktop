use super::*;
impl Driver {
    pub(super) fn review_application_capture(&mut self, kind: &str, variable: &str) -> Result<()> {
        let Some(binary) = env::var_os(variable) else {
            return Ok(());
        };
        let binary = PathBuf::from(binary);
        require(
            binary.starts_with("/nix/store") && binary.is_file(),
            "Immutable review application required",
        )?;
        self.hide_shell()?;
        let before = self.tree()?;
        let profile = self.run.join("data").join(format!("review-{kind}"));
        fs::create_dir_all(&profile)?;
        let previous_vars = self.vars.clone();
        self.vars
            .retain(|key, _| !key.starts_with("CODEX_") && !key.starts_with("OPENAI_"));
        self.vars.insert(
            "CODEX_HOME".into(),
            profile.join("codex-home").display().to_string(),
        );
        self.vars.insert("CODEX_MULTI_LAUNCH".into(), "1".into());
        self.vars
            .insert("CODEX_LINUX_DISABLE_USAGE_REPORTING".into(), "1".into());
        let process_count = self.processes.len();
        let profile_arg = format!("--user-data-dir={}", profile.display());
        let class_arg = format!("--class=org.lumen.review-{kind}");
        let mut args = vec![
            "--ozone-platform=wayland",
            "--no-first-run",
            "--no-default-browser-check",
            profile_arg.as_str(),
            class_arg.as_str(),
        ];
        if kind == "emoji" {
            args = vec!["--standalone"];
        } else if self.opt.theme == "dark" {
            args.push("--force-dark-mode");
        }
        if kind == "chatgpt" {
            args.push("--app=https://chatgpt.com");
        }
        self.launch(&binary, &args, &format!("review-{kind}"))?;
        let observed = self.place_application(kind, &before)?;
        self.save_application(kind, &observed)?;
        self.processes.truncate(process_count);
        self.vars = previous_vars;
        Ok(())
    }
    pub(super) fn place_application(&self, kind: &str, before: &Value) -> Result<Value> {
        let mut observed = Value::Null;
        self.wait_for("Disposable application window", || {
            let tree = self.tree()?;
            if let Some(node) = find_node(&tree, &|n| {
                n["app_id"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty() && id != "org.quickshell")
                    && find_node(&before, &|old| old["id"] == n["id"]).is_none()
            }) {
                observed = node.clone();
                Ok(true)
            } else {
                Ok(false)
            }
        })?;
        let scale = env::var("LUMEN_RELEASE_SCALE")
            .unwrap_or("1".into())
            .parse::<f64>()?;
        let width = (2560.0 / scale - 100.0).min(if self.opt.window_visuals {
            2500.0
        } else {
            1500.0
        }) as i64;
        let height = (1440.0 / scale - 160.0).min(1000.0) as i64;
        let placement = if kind == "emoji" {
            "floating enable, move position center, focus".to_owned()
        } else {
            format!(
                "floating enable, resize set width {width} px height {height} px, move position center, focus"
            )
        };
        self.run_command(
            "swaymsg",
            &[&format!("[con_id={}] {placement}", observed["id"])],
        )?;
        thread::sleep(Duration::from_secs(5));
        let settled = self.tree()?;
        if let Some(node) = find_node(&settled, &|n| {
            n["focused"] == true
                && n["app_id"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty() && id != "org.quickshell")
        }) {
            observed = node.clone();
        }
        self.run_command(
            "swaymsg",
            &[&format!("[con_id={}] {placement}", observed["id"])],
        )?;
        thread::sleep(Duration::from_millis(700));
        self.capture(&format!("{kind}-app.png"))?;
        Ok(observed)
    }
    fn hide_shell(&self) -> Result<()> {
        if find_node(&self.tree()?, &|n| n["app_id"] == "org.quickshell").is_some() {
            self.run_command("swaymsg", &["[app_id=\"org.quickshell\"] move scratchpad"])?;
        }
        Ok(())
    }
    fn save_application(&self, kind: &str, observed: &Value) -> Result<()> {
        save_json(&self.run.join(format!("{kind}-tree.json")), &self.tree()?)?;
        save_json(
            &self.run.join(format!("{kind}-capture.json")),
            &json!({"window":observed["name"],"profile":"disposable","credentialsProvided":false}),
        )?;
        if self.opt.window_visuals {
            self.window_visual_capture(&observed)?;
        }
        Ok(())
    }
}
