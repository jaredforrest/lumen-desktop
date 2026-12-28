use super::*;
impl Fixture {
    pub(super) fn start(
        &mut self,
        log: &str,
        command: &str,
        args: &[&str],
        piped: bool,
    ) -> Result<usize> {
        self.children.launch(
            command,
            args,
            &self.vars,
            &self.options.output.join(log),
            piped,
        )
    }
    pub(super) fn start_compositor(&mut self, log: &str) -> Result<()> {
        let sock = PathBuf::from(self.vars.get("SWAYSOCK").ok_or("Missing socket")?);
        if sock.exists() {
            require(!live_socket(&sock), "Old compositor socket remains live")?;
            fs::remove_file(&sock)?;
        }
        let config = path(&self.private.join("sway.conf"));
        let sway = path(&self.options.sway);
        self.compositor = self.start(log, &sway, &["--unsupported-gpu", "-c", &config], false)?;
        wait("compositor IPC", || Ok(live_socket(&sock).then_some(())))?;
        let display = wait("Wayland display", || {
            Ok(fs::read_dir(self.private.join("r"))?
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .find(|p| {
                    p.file_name().is_some_and(|name| {
                        let name = name.to_string_lossy();
                        name.starts_with("wayland-") && !name.ends_with(".lock")
                    }) && live_socket(p)
                })
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())))
        })?;
        self.vars.insert("WAYLAND_DISPLAY".into(), display);
        Ok(())
    }
    pub(super) fn snapshot(&self) -> Result<Value> {
        let proxy = Proxy::new(
            &self.connection,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.lumendesktop.Notifications",
        )?;
        let raw: String = proxy.call("Snapshot", &())?;
        Ok(serde_json::from_str(&raw)?)
    }
    pub(super) fn notify(&self, label: &str, icon: &str, image: bool) -> Result<u32> {
        use std::collections::HashMap;
        use zbus::zvariant::Value as BusValue;
        let proxy = Proxy::new(
            &self.connection,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )?;
        let mut hints: HashMap<&str, BusValue<'_>> = HashMap::new();
        if image {
            hints.insert(
                "image-data",
                BusValue::new((1i32, 1i32, 4i32, true, 8i32, 4i32, vec![255u8, 0, 0, 255])),
            );
        }
        let action_label = format!("Private action {label}");
        let actions = vec!["default", action_label.as_str()];
        let id: u32 = proxy.call(
            "Notify",
            &(
                "Fixture",
                0u32,
                icon,
                format!("Private subject {label}"),
                format!("Private body {label}"),
                actions,
                hints,
                0i32,
            ),
        )?;
        Ok(id)
    }
    pub(super) fn ipc(&self, target: &str, method: &str, args: &[&str]) -> Result<String> {
        let qml = path(&self.qml);
        let mut all = vec!["-p", qml.as_str(), "ipc", "call", target, method];
        all.extend_from_slice(args);
        call("quickshell", &all, &self.vars)
    }
    pub(super) fn ui(&self, target: &str) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc(target, "status", &[])?)?)
    }
    pub(super) fn preference(&self, value: &str) -> Result<()> {
        save(
            &self.private.join("settings.json"),
            &json!({"notifications":{"preview":value,"policies":{}}}),
        )
    }
}
