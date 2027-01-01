use super::*;
pub(super) struct Keyboard {
    child: Child,
    input: std::process::ChildStdin,
    output: BufReader<std::process::ChildStdout>,
    serial: u32,
}
impl Keyboard {
    pub(super) fn start(tool: &Path, envs: &BTreeMap<String, String>, log: &Path) -> Result<Self> {
        let stderr = File::create(log)?;
        let mut child = Command::new(tool)
            .env_clear()
            .envs(envs)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(stderr))
            .spawn()?;
        let input = child.stdin.take().ok_or("Keyboard stdin")?;
        let mut output = BufReader::new(child.stdout.take().ok_or("Keyboard stdout")?);
        let mut line = String::new();
        output.read_line(&mut line)?;
        truth(
            line.trim() == "ready",
            "Physical keyboard did not become ready",
        )?;
        Ok(Self {
            child,
            input,
            output,
            serial: 0,
        })
    }
    fn event(&mut self, op: char, value: u32, pressed: u32) -> Result<()> {
        self.serial += 1;
        writeln!(self.input, "{op} {} {value} {pressed}", self.serial)?;
        self.input.flush()?;
        let mut ack = String::new();
        self.output.read_line(&mut ack)?;
        truth(
            ack.trim() == format!("ack {}", self.serial),
            "Physical keyboard acknowledgement mismatch",
        )
    }
    pub(super) fn special(&mut self, name: &str) -> Result<()> {
        let code = match name {
            "Escape" => 1,
            "Tab" => 15,
            "Return" => 28,
            "space" => 57,
            _ => return Err(fail("Unsupported physical key")),
        };
        self.event('k', code, 1)?;
        self.event('k', code, 0)
    }
    fn text(&mut self, value: &str) -> Result<()> {
        for letter in value.chars() {
            let code = if letter == '-' {
                12
            } else {
                let lower = letter.to_ascii_lowercase();
                [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)]
                    .into_iter()
                    .find_map(|(row, start)| row.find(lower).map(|index| start + index as u32))
                    .ok_or("Unsupported physical text")?
            };
            self.event('k', code, 1)?;
            self.event('k', code, 0)?;
        }
        Ok(())
    }
}
impl Drop for Keyboard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) struct Managed(Child);
impl Deref for Managed {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}
impl DerefMut for Managed {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}
impl Drop for Managed {
    fn drop(&mut self) {
        let Ok(group) = libc::pid_t::try_from(self.0.id()) else {
            return;
        };
        if group > 1 && matches!(self.0.try_wait(), Ok(None)) {
            // SAFETY: This unreaped process-group leader must resume before it can handle SIGTERM.
            unsafe { libc::killpg(group, libc::SIGCONT) };
            let _ = crate::checked_group::stop(
                &mut self.0, libc::SIGTERM, std::time::Duration::from_secs(3),
            );
        }
    }
}

pub(super) fn live(path: &Path, child: &mut Child) -> Result<()> {
    truth(
        child.try_wait()?.is_none() && client_state(path)?["dirty"] == true,
        "Dirty bystander exited",
    )
}
pub(super) fn bystander_live(
    (path, child): (&Path, &mut Child),
    node: &Value,
    envs: &BTreeMap<String, String>,
    sway: &Path,
    keyboard: &mut Keyboard,
) -> Result<()> {
    live(path, child)?;
    let before = client_state(path)?;
    let command = format!(
        "[con_id={}] focus",
        node["id"].as_i64().ok_or("bystander id")?
    );
    call(&sway.with_file_name("swaymsg"), &["-r", &command], envs)?;
    keyboard.text("still-dirty-")?;
    wait("bystander physical text and heartbeat", || {
        let value = client_state(path)?;
        Ok((value["ticks"].as_u64().unwrap_or_default()
            > before["ticks"].as_u64().unwrap_or_default()
            && value["text"].as_str().unwrap_or_default().len()
                > before["text"].as_str().unwrap_or_default().len())
        .then_some(()))
    })
}
pub(super) fn launch_client(
    root: &Path,
    envs: &BTreeMap<String, String>,
    name: &str,
    app_id: &str,
    title: &str,
) -> Result<(Managed, PathBuf)> {
    let executable = env::current_exe()?.with_file_name("lumen-force-quit-client");
    let receipt = root.join(format!("{name}.json"));
    let child = spawn(
        &executable,
        &[app_id, title, s(&receipt)?],
        envs,
        &root.join(format!("{name}.log")),
    )?;
    Ok((Managed(child), receipt))
}
