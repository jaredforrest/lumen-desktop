use super::{
    Command, Connection, Duration, PathBuf, Registration, Result, Runtime,
    Value, contains_focus, context, focused, fs,
};
impl Runtime {
    pub(super) async fn name_has_owner(conn: &Connection, name: &str) -> bool {
        let Ok(proxy) = zbus::Proxy::new(
            conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        else {
            return false;
        };
        proxy
            .call::<_, _, bool>("NameHasOwner", &(name,))
            .await
            .unwrap_or(false)
    }
    async fn owner_pid(conn: &Connection, name: &str) -> Result<u32> {
        let proxy = zbus::Proxy::new(
            conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .map_err(|e| e.to_string())?;
        proxy
            .call::<_, _, u32>("GetConnectionUnixProcessID", &(name,))
            .await
            .map_err(|e| e.to_string())
    }
    fn helper_for_window(owner_pid: u32, window_pid: u32) -> bool {
        let proc = PathBuf::from("/proc").join(owner_pid.to_string());
        let Ok(cmdline) = fs::read(proc.join("cmdline")) else {
            return false;
        };
        let helper = cmdline.split(|byte| *byte == 0).any(|arg| {
            arg.rsplit(|byte| *byte == b'/').next() == Some(b"export-helper".as_slice())
        });
        if !helper {
            return false;
        }
        let Ok(status) = fs::read_to_string(proc.join("status")) else {
            return false;
        };
        let parent = status.lines().find_map(|line| {
            line.strip_prefix("PPid:")
                .and_then(|value| value.trim().parse::<u32>().ok())
        });
        parent == Some(window_pid)
    }
    async fn tree() -> Result<Value> {
        let output = tokio::time::timeout(
            Duration::from_secs(2),
            Command::new("swaymsg")
                .args(["-r", "-t", "get_tree"])
                .output(),
        )
        .await
        .map_err(|_| "Sway tree timed out")?
        .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("Sway tree unavailable".into());
        }
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
    }

    async fn window_registration(
        &self,
        conn: &Connection,
        window: Option<&Value>,
    ) -> (Option<Registration>, String) {
        let (mut item, old_output) = {
            let state = self.state.lock().await;
            (
                window
                    .and_then(|window| window["window"].as_u64())
                    .and_then(|id| u32::try_from(id).ok())
                    .and_then(|id| state.registrations.get(&id).cloned()),
                state.output_name.clone(),
            )
        };
        if let (Some(reg), Some(win)) = (&item, window) {
            let owner_pid = Self::owner_pid(conn, &reg.owner).await;
            let window_pid = win["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok());
            if !owner_pid.is_ok_and(|owner_pid| {
                window_pid.is_some_and(|window_pid| {
                    owner_pid == window_pid || Self::helper_for_window(owner_pid, window_pid)
                })
            }) {
                item = None;
            }
        }

        (item, old_output)
    }

    pub(super) async fn current(
        &self,
        conn: &Connection,
    ) -> Result<(
        Option<Value>,
        Option<Registration>,
        String,
        String,
        Option<(Option<String>, i64)>,
    )> {
        let tree = Self::tree().await?;
        let window = focused(&tree).cloned();
        let window_context = window
            .as_ref()
            .and_then(|win| win["id"].as_i64())
            .and_then(|id| context(&tree, id));
        let output = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|node| node["type"] == "output" && contains_focus(node))
            .and_then(|node| node["name"].as_str())
            .map(str::to_owned);
        let (item, old_output) = self.window_registration(conn, window.as_ref()).await;
        let token = if let (Some(win), Some(reg)) = (&window, &item) {
            format!(
                "{}:{}:{}",
                win["id"].as_i64().unwrap_or(0),
                win["window"].as_i64().unwrap_or(0),
                reg.epoch
            )
        } else {
            String::new()
        };
        Ok((
            window,
            item,
            token,
            output.unwrap_or(old_output),
            window_context,
        ))
    }
}
