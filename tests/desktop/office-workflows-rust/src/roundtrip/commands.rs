use super::*;

impl Workflow {
    pub(super) fn new(options: Options) -> Self {
        Self {
            options,
            commands: Vec::new(),
            capabilities: Vec::new(),
        }
    }
    pub(super) fn out(&self, name: &str) -> PathBuf {
        self.options.output.join(name)
    }
    pub(super) fn call(
        &mut self,
        label: &str,
        command: Vec<String>,
        required: bool,
    ) -> Result<CallResult> {
        let (program, args) = command.split_first().ok_or("Empty office command")?;
        let stdout_path = self.out(&format!("{label}.stdout"));
        let stderr_path = self.out(&format!("{label}.stderr"));
        let mut child = Command::new(program)
            .args(args)
            .stdout(Stdio::from(File::create(&stdout_path)?))
            .stderr(Stdio::from(File::create(&stderr_path)?))
            .spawn()?;
        let status = match child.wait_timeout(Duration::from_secs(60))? {
            Some(status) => status,
            None => {
                child.kill()?;
                child.wait()?;
                return Err(error(format!("Office command timed out: {label}")));
            }
        };
        let stdout = String::from_utf8(fs::read(stdout_path)?)?;
        let stderr = String::from_utf8(fs::read(stderr_path)?)?;
        let returncode = status.code().unwrap_or(-1);
        self.commands.push(json!({"label":label,"command":command,"returncode":returncode,
                    "stdoutSha256":sha(stdout.as_bytes()),"stderrSha256":sha(stderr.as_bytes())}));
        ensure(
            !required || returncode == 0,
            format!("{label} failed; inspect retained stderr"),
        )?;
        Ok(CallResult {
            stdout,
            stderr,
            returncode,
        })
    }
    pub(super) fn capability(&mut self, id: &str, action: &str, status: &str, evidence: Value) {
        let mut item = json!({"id":id,"action":action,"status":status});
        if let (Some(target), Some(fields)) = (item.as_object_mut(), evidence.as_object()) {
            target.extend(fields.clone());
        }
        self.capabilities.push(item);
    }
    pub(super) fn action_list(items: &[(String, Value)]) -> Result<Vec<String>> {
        let mut args = Vec::new();
        for (name, data) in items {
            args.push("--cmd".into());
            args.push(format!("{name}={}", serde_json::to_string(data)?));
        }
        Ok(args)
    }
    pub(super) fn assert_source(path: &Path, expected: &str) -> Result<()> {
        ensure(
            formats::digest(path)? == expected,
            format!("Source mutated: {}", path.display()),
        )
    }
    pub(super) fn inspect(name: &str, path: &Path) -> Result<Value> {
        match name {
            "writer" => formats::writer(path),
            "sheet" => formats::spreadsheet(path),
            "slides" => formats::presentation(path),
            _ => Err(error("Unknown office provider")),
        }
    }
}
