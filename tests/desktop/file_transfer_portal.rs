// Qt Wayland requests FileTransfer ahead of text/uri-list. The private
// session bus has no desktop portal. Forward the actual peer descriptors
// without mounting FUSE or connecting to the user's document portal.
use std::fs;
use std::{collections::HashMap, os::fd::AsRawFd};
use zbus::{
    fdo,
    zvariant::{OwnedFd, OwnedValue},
};
type Options = HashMap<String, OwnedValue>;
#[derive(Default)]
struct Transfers {
    next: u64,
    pending: HashMap<String, Vec<OwnedFd>>,
}
#[zbus::interface(name = "org.freedesktop.portal.FileTransfer")]
impl Transfers {
    fn start_transfer(&mut self, _options: Options) -> String {
        self.next += 1;
        let key = self.next.to_string();
        self.pending.insert(key.clone(), vec![]);
        key
    }
    fn add_files(
        &mut self,
        key: String,
        files: Vec<OwnedFd>,
        _options: Options,
    ) -> fdo::Result<()> {
        self.pending
            .get_mut(&key)
            .ok_or_else(|| fdo::Error::InvalidArgs(key))?
            .extend(files);
        Ok(())
    }
    fn retrieve_files(&self, key: String, _options: Options) -> fdo::Result<Vec<String>> {
        let files = self
            .pending
            .get(&key)
            .ok_or_else(|| fdo::Error::InvalidArgs(key))?;
        files
            .iter()
            .map(|fd| {
                let file = fs::read_link(format!("/proc/self/fd/{}", fd.as_raw_fd()))
                    .map_err(|e| fdo::Error::Failed(e.to_string()))?;
                file.into_os_string()
                    .into_string()
                    .map_err(|_| fdo::Error::Failed("Non-UTF8 offer".into()))
            })
            .collect()
    }
    fn stop_transfer(&mut self, key: String) {
        self.pending.remove(&key);
    }
}
pub(super) fn serve(
    address: &str,
) -> Result<zbus::blocking::Connection, Box<dyn std::error::Error>> {
    Ok(zbus::blocking::connection::Builder::address(address)?
        .serve_at("/org/freedesktop/portal/documents", Transfers::default())?
        .name("org.freedesktop.portal.Documents")?
        .build()?)
}
