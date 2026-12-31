use super::{
    Command, Duration, Instant, Path, Service, Stdio, Value, Write, env, files, json, thread,
};
impl Service {
    pub(super) fn run_json(
        &self,
        program: &str,
        args: &[&str],
        request: Option<&Value>,
        seconds: u64,
    ) -> Result<Value, String> {
        let mut child = Command::new("timeout")
            .arg(format!("{seconds}s"))
            .arg(program)
            .args(args)
            .stdin(if request.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "The file service is unavailable".to_owned())?;
        if let Some(value) = request {
            let mut input = child
                .stdin
                .take()
                .ok_or("The file service is unavailable")?;
            writeln!(input, "{value}").map_err(|_| "The file service stopped")?;
        }
        let output = child
            .wait_with_output()
            .map_err(|_| "The file service stopped")?;
        if !output.status.success() {
            return Err("The file service could not complete this request".into());
        }
        if output.stdout.len() > 8 * 1024 * 1024 {
            return Err("The file service response is too large".into());
        }
        let result: Value = serde_json::from_slice(&output.stdout)
            .map_err(|_| "The file service returned invalid JSON")?;
        if let Some(error) = result["error"].as_str() {
            return Err(error.to_owned());
        }
        Ok(result)
    }

    pub(super) fn jobs(&self, request: &Value) -> Result<Value, String> {
        let command = env::var("LUMEN_FILE_JOBS_BIN").unwrap_or_else(|_| "lumen-file-jobs".into());
        self.run_json(&command, &["request"], Some(request), 8)
    }

    pub(super) fn clipboard(&self, request: &Value) -> Result<Value, String> {
        self.run_json("lumen-file-clipboard-client", &[], Some(request), 8)
    }

    pub(super) fn run_open(&self, path: &Path) -> Result<(), String> {
        let uri = files::uri(path);
        let mut command = Command::new("timeout");
        command.arg("12s");
        if env::var("LUMEN_LAUNCH_SCOPES").as_deref() == Ok("1") {
            command.args(["lumen-launch-app", "--"]);
        }
        let status = command
            .args(["xdg-open", &uri])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "The application launcher is unavailable")?;
        if !status.success() {
            return Err("The application launcher reported a failure".into());
        }
        Ok(())
    }

    pub(super) fn run_job(
        &self,
        operation: &str,
        source: &Path,
        destination: Option<&Path>,
    ) -> Result<(), String> {
        let response = self.jobs(&json!({"action":"job-start","operation":operation,"paths":[source],
                    "destination":destination,"conflict":"skip"}))?;
        let id = response["job"].as_str().ok_or("Missing file job ID")?;
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let state = self.jobs(&json!({"action":"job-status"}))?;
            if let Some(job) = state["jobs"]
                .as_array()
                .and_then(|jobs| jobs.iter().find(|job| job["id"] == id))
            {
                match job["state"].as_str().unwrap_or("") {
                    "running" | "cancelling" | "queued" => (),
                    "complete" => return Self::check_destination(job, source, destination),
                    _ => {
                        return Err(job["errors"]
                            .as_array()
                            .and_then(|errors| errors.first())
                            .and_then(Value::as_str)
                            .unwrap_or("File operation failed")
                            .to_owned());
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(
                    "File operation did not finish in time; check its status before retrying"
                        .into(),
                );
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn check_destination(
        job: &Value,
        source: &Path,
        destination: Option<&Path>,
    ) -> Result<(), String> {
        if let Some(folder) = destination {
            let expected = folder.join(source.file_name().ok_or("Invalid source name")?);
            if job["selected"].as_str() != expected.to_str() {
                return Err("An item with this name already exists; nothing was replaced".into());
            }
        }
        Ok(())
    }
}
