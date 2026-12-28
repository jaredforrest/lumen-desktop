use super::*;

impl Native {
    pub(super) fn verify_portal(&mut self, facts: &mut Value, manifest: &Path) -> Result<()> {
        let address = self
            .env
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("portal bus")?
            .clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let builder = zbus::connection::Builder::address(address.as_str())?;
        let connection = runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(500), builder.build()).await
        })??;
        let owners = self.provider_owners(&runtime, &connection)?;
        ensure(
            owners["org.freedesktop.impl.portal.desktop.gtk"]["pid"] == facts["backendPid"],
            "Portal backend owner changed",
        )?;
        let property: zbus::zvariant::OwnedValue = runtime.block_on(async {
            let proxy = zbus::Proxy::new(
                &connection,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.DBus.Properties",
            )
            .await?;
            proxy
                .call("Get", &("org.freedesktop.portal.FileChooser", "version"))
                .await
        })?;
        let version = u32::try_from(property)?;
        ensure(version >= 3, "Portal FileChooser interface too old")?;
        facts["owners"] = json!(owners);
        facts["fileChooserVersion"] = json!(version);
        self.monitor_portal(manifest, address)
    }
    pub(super) fn provider_owners(
        &self,
        runtime: &tokio::runtime::Runtime,
        connection: &zbus::Connection,
    ) -> Result<serde_json::Map<String, Value>> {
        let mut owners = serde_json::Map::new();
        for name in [
            "org.freedesktop.portal.Desktop",
            "org.freedesktop.impl.portal.desktop.gtk",
        ] {
            let owner: String = runtime.block_on(async {
                let proxy = zbus::Proxy::new(
                    connection,
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                )
                .await?;
                proxy.call("GetNameOwner", &(name,)).await
            })?;
            let pid: u32 = runtime.block_on(async {
                let proxy = zbus::Proxy::new(
                    connection,
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                )
                .await?;
                proxy
                    .call("GetConnectionUnixProcessID", &(owner.as_str(),))
                    .await
            })?;
            owners.insert(name.into(), json!({"owner":owner,"pid":pid}));
            let maps = fs::read(format!("/proc/{pid}/maps"))?;
            ensure(
                maps.len() < 4 * 1024 * 1024,
                "Portal provider maps exceed evidence budget",
            )?;
            fs::write(self.out.join(format!("portal-{pid}-maps.txt")), maps)?;
        }
        Ok(owners)
    }
    pub(super) fn monitor_portal(&mut self, manifest: &Path, address: String) -> Result<()> {
        let tools: Value = serde_json::from_slice(&fs::read(manifest)?)?;
        let monitor = Path::new(tools["bus"].as_str().ok_or("portal bus tool")?)
            .parent()
            .ok_or("portal bus directory")?
            .join("dbus-monitor");
        ensure(
            monitor.is_file() && monitor.starts_with("/nix/store"),
            "Immutable portal monitor missing",
        )?;
        self.launch(
            &[
                monitor.display().to_string(),
                "--address".into(),
                address,
                "type='method_call',interface='org.freedesktop.portal.FileChooser'".into(),
            ],
            "portal-requests.log",
        )?;
        Ok(())
    }
}
