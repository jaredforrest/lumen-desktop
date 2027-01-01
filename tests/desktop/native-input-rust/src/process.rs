use super::*;
#[path = "../../fixture-support/private_bus.rs"]
mod private_bus;
include!("../../fixture-support/session_bus.rs");

pub(super) fn call_with_env(
    program: &str,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<Vec<u8>> {
    let result = Command::new("timeout")
        .arg("10s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(values)
        .output()?;
    ensure(
        result.status.success(),
        format!(
            "{program} {args:?} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(result.stdout)
}

impl Session {
    pub fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(call_with_env(program, args, &self.env)?)?
            .trim()
            .to_owned())
    }
    pub fn swaymsg(&self, args: &[&str]) -> Result<Value> {
        let executable = self
            .sway
            .parent()
            .map(|p| p.join("swaymsg"))
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from("swaymsg"));
        serde_json::from_str(&self.call(&s(&executable), args)?).map_err(Into::into)
    }
    pub fn ipc(&self, command: &str) -> Result<()> {
        let result = self.swaymsg(&[command])?;
        ensure(
            result
                .as_array()
                .is_some_and(|rows| rows.iter().all(|v| v["success"] == true)),
            format!("Sway rejected {command}: {result}"),
        )
    }
    pub fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        log: &str,
        interactive: bool,
    ) -> Result<usize> {
        let file = File::create(self.out.join(log))?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.env)
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        let mut argv = vec![program.to_owned()];
        argv.extend(args.iter().map(|v| (*v).to_owned()));
        self.children.push(Managed { child, argv });
        Ok(self.children.len() - 1)
    }
    pub fn write(&mut self, index: usize, value: &str) -> Result<()> {
        let stream = self.children[index]
            .child
            .stdin
            .as_mut()
            .ok_or("Interactive stdin missing")?;
        stream.write_all(value.as_bytes())?;
        stream.flush()?;
        Ok(())
    }
    pub fn process_status(&mut self) -> Value {
        Value::Array(
            self.children
                .iter_mut()
                .map(|m| {
                    json!({"argv":m.argv,
                    "returncode":m.child.try_wait().ok().flatten().and_then(|s|s.code())})
                })
                .collect(),
        )
    }
}
