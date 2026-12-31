use super::*;
mod compositor;
struct Managed {
    child: Child,
    argv: Vec<String>,
}
pub struct Session {
    pub out: PathBuf,
    pub env: BTreeMap<String, String>,
    pub root: TempDir,
    pub sway: PathBuf,
    children: Vec<Managed>,
}
impl Session {
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
    pub fn child_pid(&self, index: usize) -> u32 {
        self.children[index].child.id()
    }
    pub fn existing(output: &Path, launcher: &Path, sway: &Path, prefix: &str) -> Result<Self> {
        let scratch = output.join(".native-input-init");
        let mut session = Self::new(&scratch, launcher, sway, prefix)?;
        fs::remove_dir(&scratch)?;
        session.out = fs::canonicalize(output)?;
        Ok(session)
    }
    pub fn new(output: &Path, launcher: &Path, sway: &Path, _prefix: &str) -> Result<Self> {
        ensure(
            !output.exists(),
            format!("Fresh output directory required: {}", output.display()),
        )?;
        fs::create_dir_all(output)?;
        let out = fs::canonicalize(output)?;
        let root = private_runtime_root()?;
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700))?;
        let mut values = env::vars().collect::<BTreeMap<_, _>>();
        values.insert("HOME".into(), s(root.path()));
        values.insert("XDG_RUNTIME_DIR".into(), s(root.path()));
        for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
            values.insert(
                format!("XDG_{key}_HOME"),
                s(&root.path().join(key.to_lowercase())),
            );
        }
        for key in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "SWAYSOCK",
            "DBUS_SESSION_BUS_ADDRESS",
            "AT_SPI_BUS_ADDRESS",
            "PULSE_SERVER",
            "PIPEWIRE_REMOTE",
        ] {
            values.remove(key);
        }
        let printed = call_with_env(&s(launcher), &["--print-env0"], &values)?;
        values.extend(parse_env0(&printed));
        // The launcher's packaged PATH is retained; all writable state stays private.
        values.insert("HOME".into(), s(root.path()));
        values.insert("XDG_RUNTIME_DIR".into(), s(root.path()));
        for key in ["CONFIG", "STATE", "CACHE", "DATA"] {
            values.insert(
                format!("XDG_{key}_HOME"),
                s(&root.path().join(key.to_lowercase())),
            );
        }
        for key in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "SWAYSOCK",
            "DBUS_SESSION_BUS_ADDRESS",
            "AT_SPI_BUS_ADDRESS",
            "PULSE_SERVER",
            "PIPEWIRE_REMOTE",
        ] {
            values.remove(key);
        }
        Ok(Self {
            out,
            env: values,
            root,
            sway: sway.to_owned(),
            children: Vec::new(),
        })
    }
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.env.insert(key.into(), value.into());
    }
    pub fn set_many(&mut self, pairs: &[(&str, &str)]) {
        for (key, value) in pairs {
            self.set(key, *value);
        }
    }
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
        Value::Array(self.children.iter_mut().map(|m|json!({"argv":m.argv,
                    "returncode":m.child.try_wait().ok().flatten().and_then(|s|s.code())})).collect())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        for managed in self.children.iter_mut().rev() {
            if managed.child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::killpg(managed.child.id() as i32, libc::SIGTERM);
                }
            }
        }
        for managed in self.children.iter_mut().rev() {
            let until = Instant::now() + Duration::from_secs(5);
            while managed.child.try_wait().ok().flatten().is_none() {
                if Instant::now() >= until {
                    unsafe {
                        libc::killpg(managed.child.id() as i32, libc::SIGKILL);
                    }
                    let _ = managed.child.wait();
                    break;
                }
                pause(20);
            }
        }
    }
}
