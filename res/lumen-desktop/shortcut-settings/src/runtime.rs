//! Informational compositor-load witness, never an authentication boundary.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
            net::UnixStream,
        },
    },
    path::{Path, PathBuf},
    time::Duration,
};
mod observation;
pub use observation::observe;
use observation::observe_with_timeout;
type Result<T> = std::result::Result<T, String>;
fn record_path() -> Result<PathBuf> {
    let dir =
        PathBuf::from(env::var("XDG_RUNTIME_DIR").map_err(|_| "Session runtime unavailable")?)
            .join("lumen-desktop");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let metadata = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    if !metadata.is_dir()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err("Unsafe shortcut runtime directory".into());
    }
    Ok(dir.join("shortcuts-runtime.json"))
}

fn credentials(stream: &UnixStream) -> Result<libc::ucred> {
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: SO_PEERCRED writes one ucred into the supplied sized output.
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &raw mut size,
        )
    } != 0
        || size as usize != std::mem::size_of::<libc::ucred>()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || peer.uid != unsafe { libc::geteuid() }
        || peer.pid <= 0
    {
        return Err("Compositor peer identity unavailable".into());
    }
    Ok(peer)
}
fn connect() -> Result<(UnixStream, Value)> {
    let path = env::var("SWAYSOCK").map_err(|_| "No compositor session is connected")?;
    let before = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
    if !before.file_type().is_socket() || before.uid() != unsafe { libc::geteuid() } {
        return Err("Foreign or linked compositor socket".into());
    }
    let stream = UnixStream::connect(&path).map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(500)))
        .map_err(|e| e.to_string())?;
    let peer = credentials(&stream)?;
    let after = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if before.dev() != after.dev() || before.ino() != after.ino() || before.uid() != after.uid() {
        return Err("Compositor socket changed during observation".into());
    }
    let stat = fs::read_to_string(format!("/proc/{}/stat", peer.pid)).map_err(|e| e.to_string())?;
    let start = stat
        .rsplit_once(") ")
        .and_then(|(_, tail)| tail.split_whitespace().nth(19))
        .ok_or("Compositor process epoch unavailable")?;
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").map_err(|e| e.to_string())?;
    Ok((
        stream,
        json!({
            "socket": path,
            "dev": before.dev(),
            "ino": before.ino(),
            "owner": before.uid(),
            "pid": peer.pid,
            "start": start,
            "boot": boot.trim()
        }),
    ))
}
fn safe_record(path: &Path) -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file()
        // SAFETY: geteuid reads effective credentials without taking pointers or changing them..
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.nlink() != 1
        || metadata.mode() & 0o7777 != 0o600
    {
        return Err("Unsafe shortcut runtime witness".into());
    }
    Ok(file)
}
pub fn confirmed(source: &Path) -> Result<Value> {
    let path = record_path()?;
    let mut bytes = Vec::new();
    safe_record(&path).map_err(|error| {
            format!("Waiting for a valid compositor load witness ({error}). \
                     If this persists, start a new session with the updated compositor.")
        })?
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("Shortcut runtime witness is too large".into());
    }
    let record: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let epoch = observe(source)?;
    if record != json!({"version":1,"epoch":epoch}) {
        return Err("Shortcut runtime witness belongs to another session or generation".into());
    }
    Ok(epoch)
}
pub fn publish(source: &Path) -> Result<Value> {
    // exec_always can run before the first effects frame releases the IPC loop.
    let epoch = observe_with_timeout(source, Duration::from_secs(3))?;
    let path = record_path()?;
    if path.symlink_metadata().is_ok() {
        safe_record(&path)?;
    }
    let next = path.with_file_name(format!(".shortcuts-runtime-{}.json", std::process::id()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&next)
            .map_err(|e| e.to_string())?;
        file.write_all(json!({"version":1,"epoch":epoch}).to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&next, &path).map_err(|e| e.to_string())?;
        Ok(())
    })();
    let _ = fs::remove_file(next);
    result?;
    Ok(epoch)
}
