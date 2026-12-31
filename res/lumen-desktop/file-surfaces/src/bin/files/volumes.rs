use super::{
    Command, FileExt, MountExt, Path, Service, Stdio, Value, VolumeExt, VolumeMonitorExt, json,
};
impl Service {
    pub(super) fn volumes(&self) -> Value {
        let rows: Vec<Value> = gio::VolumeMonitor::get().mounts().into_iter().filter_map(|mount| {
            let volume = mount.volume()?;
            let device = volume.identifier("unix-device")?;
            let path = mount.root().path()?;
            Some(json!({"name":mount.name().to_string(),"path":path,"device":device.to_string(),
                        "eject":mount.can_unmount()}))
        }).collect();
        json!({"volumes":rows})
    }

    pub(super) fn eject(&self, path: &Path) -> Result<Value, String> {
        let mount = gio::VolumeMonitor::get()
            .mounts()
            .into_iter()
            .find(|mount| mount.root().path().as_deref() == Some(path))
            .ok_or("This volume cannot be unmounted")?;
        if !mount.can_unmount() {
            return Err("This volume cannot be unmounted".into());
        }
        let device = mount
            .volume()
            .and_then(|volume| volume.identifier("unix-device"))
            .ok_or("This volume cannot be unmounted")?;
        let status = Command::new("timeout")
            .args([
                "20s",
                "udisksctl",
                "unmount",
                "--block-device",
                device.as_str(),
                "--no-user-interaction",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "Unable to unmount this volume")?;
        if !status.success() {
            return Err("Unable to unmount this volume".into());
        }
        Ok(json!({"ok":true}))
    }
}
