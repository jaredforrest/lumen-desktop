use super::{
    AsRawFd, CString, Facts, File, FromRawFd, Identity, Instant, JobResult, OsStr, OsStrExt, fs,
};
pub(super) fn name(value: &OsStr) -> JobResult<CString> {
    CString::new(value.as_bytes()).map_err(|_| "Invalid Trash path".into())
}

pub(crate) fn open_at(
    parent: libc::c_int,
    path: &OsStr,
    flags: libc::c_int,
    mode: libc::mode_t,
) -> JobResult<File> {
    let path = name(path)?;
    // SAFETY: path is terminated and the variadic creation mode is always supplied.
    let fd = unsafe { libc::openat(parent, path.as_ptr(), flags | libc::O_CLOEXEC, mode) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: Only a successfully opened descriptor is transferred once to File.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn stat_fd(file: &File) -> JobResult<libc::stat> {
    // SAFETY: All Linux stat integer fields permit zero initialization.
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: The File keeps its fd open and info is exclusive writable stat storage.
    if unsafe { libc::fstat(file.as_raw_fd(), &mut info) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(info)
}

pub(crate) fn mount_id(fd: libc::c_int) -> JobResult<u64> {
    let raw =
        fs::read_to_string(format!("/proc/self/fdinfo/{fd}")).map_err(|error| error.to_string())?;
    raw.lines()
        .find_map(|line| line.strip_prefix("mnt_id:")?.trim().parse().ok())
        .ok_or_else(|| "Native mount identity is unavailable".into())
}

pub(crate) fn identity(file: &File) -> JobResult<Identity> {
    let info = stat_fd(file)?;
    Ok(Identity {
        dev: info.st_dev,
        ino: info.st_ino,
        mode: info.st_mode,
        uid: info.st_uid,
        mount: mount_id(file.as_raw_fd())?,
    })
}

pub(crate) fn directory(parent: libc::c_int, path: &OsStr, secure: bool) -> JobResult<File> {
    let file = open_at(
        parent,
        path,
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
        0,
    )?;
    let info = stat_fd(&file)?;
    // SAFETY: getuid reads the real UID without taking pointers or requiring privileges..
    if secure && (info.st_uid != unsafe { libc::getuid() } || info.st_mode & 0o022 != 0) {
        return Err("Trash directories must be owned and writable only by this user".into());
    }
    Ok(file)
}

pub(crate) fn observed(parent: &File, path: &OsStr) -> JobResult<(Facts, u64)> {
    let file = open_at(parent.as_raw_fd(), path, libc::O_PATH | libc::O_NOFOLLOW, 0)?;
    Ok((
        Facts::from_stat(&stat_fd(&file)?),
        mount_id(file.as_raw_fd())?,
    ))
}

pub(crate) fn rename_exact(
    source: &str,
    source_dir: &File,
    target: &str,
    target_dir: &File,
) -> JobResult<()> {
    let source = name(OsStr::new(source))?;
    let target = name(OsStr::new(target))?;
    // SAFETY: Both directories stay open and both names are terminated through rename.
    if unsafe {
        libc::renameat2(
            source_dir.as_raw_fd(),
            source.as_ptr(),
            target_dir.as_raw_fd(),
            target.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

pub(crate) fn mkdir_at(parent: &File, item: &str) -> JobResult<()> {
    let item = name(OsStr::new(item))?;
    // SAFETY: The parent descriptor is borrowed and item is a live terminated component.
    if unsafe { libc::mkdirat(parent.as_raw_fd(), item.as_ptr(), 0o700) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

pub(crate) fn remove_at(
    parent: &File,
    item: &str,
    expected: Facts,
    directory_entry: bool,
) -> JobResult<()> {
    let (current, _) = observed(parent, OsStr::new(item))?;
    if directory_entry {
        if (current.dev, current.ino, current.mode) != (expected.dev, expected.ino, expected.mode) {
            return Err("A captured folder changed".into());
        }
    } else if current != expected {
        return Err("A captured item changed".into());
    }
    let item = name(OsStr::new(item))?;
    let flags = if directory_entry {
        libc::AT_REMOVEDIR
    } else {
        0
    };
    // SAFETY: The parent descriptor and C item name remain live through unlink.
    if unsafe { libc::unlinkat(parent.as_raw_fd(), item.as_ptr(), flags) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

pub(crate) fn bounded_names(
    parent: &File,
    limit: usize,
    deadline: Instant,
) -> JobResult<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(format!("/proc/self/fd/{}", parent.as_raw_fd()))
        .map_err(|error| error.to_string())?
    {
        if names.len() >= limit || Instant::now() > deadline {
            return Err("Trash inspection exceeds its declared limits; nothing was changed".into());
        }
        let value = entry
            .map_err(|error| error.to_string())?
            .file_name()
            .into_string()
            .map_err(|_| "Non-UTF-8 Trash names are unsupported")?;
        names.push(value);
    }
    names.sort();
    Ok(names)
}
