use super::{
    DirBuilderExt, MetadataExt, Path, PathBuf, failure, fs,
    token,
};
pub(super) struct PrivateDirectory(PathBuf);

pub(super) fn process_start(pid: u32) -> std::io::Result<Option<u64>> {
    let stat = match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let (_, tail) = stat
        .rsplit_once(") ")
        .ok_or_else(|| std::io::Error::other("Invalid process identity"))?;
    let start = tail
        .split_whitespace()
        .nth(19)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| std::io::Error::other("Invalid process identity"))?;
    Ok(Some(start))
}

fn stale_owner(name: &str) -> Option<(u32, u64)> {
    let mut parts = name.split('-');
    let pid = parts.next()?.parse().ok()?;
    let start = parts.next()?.parse().ok()?;
    let suffix = parts.next()?;
    if parts.next().is_some()
        || !(suffix.len() == 8 || suffix.len() == 16)
        || !suffix
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return None;
    }
    Some((pid, start))
}

impl PrivateDirectory {
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn private_base(runtime: Option<&Path>) -> Result<PathBuf, crate::captured::Unavailable> {
    let unavailable = || {
        failure(
            "provider_failure",
            "A private session runtime directory is required",
        )
    };
    let runtime = runtime.ok_or_else(unavailable)?;
    let info = fs::symlink_metadata(runtime).map_err(|_| unavailable())?;
    // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
    if !info.is_dir() || info.uid() != unsafe { libc::geteuid() } || info.mode() & 0o077 != 0 {
        return Err(unavailable());
    }
    let base = runtime.join(format!("lumen-preview-snapshots-{}", info.uid()));
    if !base.exists() {
        match fs::DirBuilder::new().mode(0o700).create(&base) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(_) => {
                return Err(failure(
                    "provider_failure",
                    "Private preview storage is unavailable",
                ));
            }
        }
    }
    let base_info = fs::symlink_metadata(&base)
        .map_err(|_| failure("provider_failure", "Private preview storage is unavailable"))?;
    if !base_info.is_dir() || base_info.uid() != info.uid() || base_info.mode() & 0o077 != 0 {
        return Err(failure(
            "provider_failure",
            "Private preview storage is unavailable",
        ));
    }
    Ok(base)
}
fn prune(base: &Path) -> Result<(), crate::captured::Unavailable> {
    for old in fs::read_dir(&base)
        .map_err(|_| failure("provider_failure", "Private preview storage is unavailable"))?
        .flatten()
    {
        let name = old.file_name();
        let Some((pid, old_start)) = name.to_str().and_then(stale_owner) else {
            continue;
        };
        let Ok(info) = old.path().symlink_metadata() else {
            continue;
        };
        if !info.is_dir()
            || info.file_type().is_symlink()
            // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
            || info.uid() != unsafe { libc::geteuid() }
        {
            continue;
        }
        if let Ok(actual) = process_start(pid) {
            if actual != Some(old_start) {
                let _ = fs::remove_dir_all(old.path());
            }
        }
    }
    Ok(())
}
pub(super) fn private_directory(
    runtime: Option<&Path>,
) -> Result<PrivateDirectory, crate::captured::Unavailable> {
    let base = private_base(runtime)?;
    prune(&base)?;
    let start = process_start(std::process::id())
        .map_err(|_| failure("provider_failure", "Preview owner identity is unavailable"))?
        .ok_or_else(|| failure("provider_failure", "Preview owner identity is unavailable"))?;
    for _ in 0..16 {
        let key = token()?;
        let directory = base.join(format!("{}-{start}-{}", std::process::id(), &key[..16]));
        match fs::DirBuilder::new().mode(0o700).create(&directory) {
            Ok(()) => return Ok(PrivateDirectory(directory)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    Err(failure(
        "provider_failure",
        "Private preview storage is unavailable",
    ))
}
