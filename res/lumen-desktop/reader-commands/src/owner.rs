use super::{MetadataExt, Owner, Reader, Result, SERVICE, SERVICE_51, fs, timeout};
fn process_start(pid: u32) -> Result<u64> {
    if pid == 0 {
        return Err("reader_unavailable".into());
    }
    let path = format!("/proc/{pid}");
    // SAFETY: geteuid takes no arguments and returns the effective UID for the procfs owner check.
    if fs::metadata(&path).map_err(|_| "reader_unavailable")?.uid() != unsafe { libc::geteuid() } {
        return Err("reader_unavailable".into());
    }
    let stat = fs::read_to_string(format!("{path}/stat")).map_err(|_| "reader_unavailable")?;
    stat.rsplit_once(") ")
        .and_then(|(_, tail)| tail.split_whitespace().nth(19))
        .and_then(|value| value.parse().ok())
        .ok_or("reader_unavailable".into())
}
impl Reader {
    pub(super) async fn owner(&self) -> Result<Owner> {
        let proxy = zbus::Proxy::new(
            &self.connection,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .map_err(|_| "reader_unavailable")?;
        let modern: bool = timeout(
            self.remaining()?,
            proxy.call("NameHasOwner", &(SERVICE_51,)),
        )
        .await
        .map_err(|_| "provider_timeout")?
        .map_err(|_| "reader_unavailable")?;
        let service = if modern { SERVICE_51 } else { SERVICE };
        let name: String = timeout(self.remaining()?, proxy.call("GetNameOwner", &(service,)))
            .await
            .map_err(|_| "provider_timeout")?
            .map_err(|_| "reader_unavailable")?;
        if !name.starts_with(':') {
            return Err("reader_unavailable".into());
        }
        self.identity(&proxy, service, name).await
    }
    async fn identity(
        &self,
        proxy: &zbus::Proxy<'_>,
        service: &'static str,
        name: String,
    ) -> Result<Owner> {
        let uid: u32 = timeout(
            self.remaining()?,
            proxy.call("GetConnectionUnixUser", &(name.as_str(),)),
        )
        .await
        .map_err(|_| "provider_timeout")?
        .map_err(|_| "reader_unavailable")?;
        let pid: u32 = timeout(
            self.remaining()?,
            proxy.call("GetConnectionUnixProcessID", &(name.as_str(),)),
        )
        .await
        .map_err(|_| "provider_timeout")?
        .map_err(|_| "reader_unavailable")?;
        // SAFETY: geteuid returns a scalar for comparison with the bus credential.
        if uid != unsafe { libc::geteuid() } {
            return Err("reader_unavailable".into());
        }
        Ok(Owner {
            service,
            name,
            uid,
            pid,
            start: process_start(pid)?,
        })
    }
}
