use super::*;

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
    pub fn wait_sway(&mut self, expected_outputs: usize) -> Result<()> {
        let socket = wait("Sway socket", 15, || {
            Ok(fs::read_dir(self.root.path())?
                .filter_map(|v| v.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|v| {
                        v.to_string_lossy().starts_with("sway-ipc")
                            && v.to_string_lossy().ends_with(".sock")
                    })
                }))
        })?;
        self.set("SWAYSOCK", s(&socket));
        wait("Sway output count", 15, || {
            Ok((self.outputs()?.len() == expected_outputs).then_some(()))
        })?;
        let wayland = wait("Wayland socket", 15, || {
            Ok(fs::read_dir(self.root.path())?
                .filter_map(|v| v.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|v| {
                        let n = v.to_string_lossy();
                        n.starts_with("wayland-") && !n.ends_with(".lock")
                    })
                }))
        })?;
        self.set(
            "WAYLAND_DISPLAY",
            wayland.file_name().unwrap().to_string_lossy().into_owned(),
        );
        Ok(())
    }
    pub fn tree(&self) -> Result<Value> {
        self.swaymsg(&["-t", "get_tree", "-r"])
    }
    pub fn outputs(&self) -> Result<Vec<Value>> {
        Ok(self
            .swaymsg(&["-t", "get_outputs", "-r"])?
            .as_array()
            .ok_or("Output list missing")?
            .iter()
            .filter(|v| v["active"] == true)
            .cloned()
            .collect())
    }
    pub fn window(&self, title: &str) -> Result<Option<Value>> {
        fn walk(node: &Value, title: &str) -> Option<Value> {
            if node["name"] == title && node["app_id"].as_str().is_some() {
                return Some(node.clone());
            }
            for key in ["nodes", "floating_nodes"] {
                if let Some(children) = node[key].as_array() {
                    for child in children {
                        if let Some(found) = walk(child, title) {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        Ok(walk(&self.tree()?, title))
    }
    pub fn capture(&self, path: &Path, args: &[&str]) -> Result<()> {
        let mut values = args.to_vec();
        let target = s(path);
        values.push(&target);
        self.call("grim", &values)?;
        Ok(())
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
