use super::*;

impl Context {
    pub(super) fn call(&self, program: &Path, args: &[&str]) -> Result<String> {
        let output = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        ensure(
            output.status.success(),
            format!(
                "{} {args:?} failed: {}",
                program.display(),
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }
    pub(super) fn named(&self, program: &str, args: &[&str]) -> Result<String> {
        self.call(Path::new(program), args)
    }
    pub(super) fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        log: &str,
        stdin: bool,
    ) -> Result<usize> {
        let file = File::create(self.opt.output.join(log))?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .process_group(0)
            .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .spawn()?;
        self.procs.push(Managed(child));
        Ok(self.procs.len() - 1)
    }
    pub(super) fn write(&mut self, index: usize, data: &str) -> Result<()> {
        let input = self.procs[index]
            .0
            .stdin
            .as_mut()
            .ok_or("Process stdin unavailable")?;
        input.write_all(data.as_bytes())?;
        input.flush()?;
        Ok(())
    }
    pub(super) fn sway(&self, command: &str, success: bool) -> Result<()> {
        let output = Command::new(&self.swaymsg)
            .args(["-r", command])
            .env_clear()
            .envs(&self.vars)
            .output()?;
        if success {
            ensure(
                output.status.success(),
                format!("Sway IPC transport failed: {command}"),
            )?;
        }
        let rows: Value = serde_json::from_slice(&output.stdout)?;
        ensure(
            rows.as_array().is_some_and(|list| {
                !list.is_empty() && list.iter().all(|r| truth(&r["success"]) == success)
            }),
            format!("Sway IPC result for {command}: {rows}"),
        )
    }
    pub(super) fn native(&self, kind: &str) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call(&self.swaymsg, &["-r", "-t", kind])?,
        )?)
    }
    pub(super) fn groups(&self) -> Result<Value> {
        Ok(self.native("get_tree")?["window_groups"].clone())
    }
    pub(super) fn group_action(&self, action: &str) -> Result<()> {
        self.sway(
            &format!(
                "lumen_window groups {} {action}",
                self.groups()?["revision"]
            ),
            true,
        )
    }
    pub(super) fn window(&self, n: usize) -> Result<Option<Value>> {
        let tree = self.native("get_tree")?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .find(|row| row["name"] == format!("Relationship {n}"))
            .cloned())
    }
    pub(super) fn group(&self, n: usize) -> Result<Value> {
        let id = self.captured[n]["id"].clone();
        self.groups()?["groups"]
            .as_array()
            .ok_or("Groups absent")?
            .iter()
            .find(|group| {
                group["members"]
                    .as_array()
                    .is_some_and(|members| members.iter().any(|member| member["id"] == id))
            })
            .cloned()
            .ok_or_else(|| fail(format!("Window {n} has no group")))
    }
}
