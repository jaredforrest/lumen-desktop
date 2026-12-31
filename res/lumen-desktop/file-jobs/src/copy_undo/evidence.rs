use super::{
    AsRawFd, Budget, CStr, CString, Digest, Facts, File, Instant, IntoRawFd, JobResult, OsStr,
    Read, Sha256, message, trash,
};
pub(super) fn names(parent: &File, limit: usize, deadline: Instant) -> JobResult<Vec<String>> {
    // read_dir on /proc/self/fd opens another descriptor without O_NOATIME.
    // Preserve the metadata of copied directories while inspecting eligibility.
    let file = trash::open_at(
        parent.as_raw_fd(),
        OsStr::new("."),
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NOATIME,
        0,
    )?;
    let fd = file.into_raw_fd();
    let raw = unsafe { libc::fdopendir(fd) };
    if raw.is_null() {
        unsafe { libc::close(fd) };
        return Err(std::io::Error::last_os_error().to_string());
    }
    struct Directory(*mut libc::DIR);
    impl Drop for Directory {
        fn drop(&mut self) {
            unsafe { libc::closedir(self.0) };
        }
    }
    let directory = Directory(raw);
    let mut result = Vec::new();
    loop {
        unsafe { *libc::__errno_location() = 0 };
        let entry = unsafe { libc::readdir(directory.0) };
        if entry.is_null() {
            if unsafe { *libc::__errno_location() } != 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            break;
        }
        let raw = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
        if raw.to_bytes() == b"." || raw.to_bytes() == b".." {
            continue;
        }
        if result.len() >= limit || Instant::now() > deadline {
            return Err(
                "Copy Undo directory inspection exceeds its node or cooperative time budget".into(),
            );
        }
        result.push(
            raw.to_str()
                .map_err(|_| "Copy Undo requires UTF-8 descendant names")?
                .to_owned(),
        );
    }
    result.sort();
    Ok(result)
}
pub(super) fn ownership(
    parent: &File,
    name: &str,
    facts: Facts,
    mount: u64,
    actual_mount: u64,
) -> JobResult<libc::stat> {
    let mut ownership: libc::stat = unsafe { std::mem::zeroed() };
    let item = CString::new(name).map_err(message)?;
    if unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            item.as_ptr(),
            &mut ownership,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if Facts::from_stat(&ownership) != facts {
        return Err("The copied item changed during ownership inspection".into());
    }
    if actual_mount != mount {
        return Err("Copy Undo does not traverse mounted contents or cross volumes".into());
    }
    if !(facts.directory() || facts.regular() || facts.symlink()) {
        return Err("Copy Undo does not remove special files".into());
    }
    Ok(ownership)
}
pub(super) fn file_hash(
    parent: &File,
    name: &str,
    facts: Facts,
    budget: &Budget,
) -> JobResult<[u8; 32]> {
    let mut file = trash::open_at(
        parent.as_raw_fd(),
        OsStr::new(name),
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOATIME,
        0,
    )?;
    if Facts::from_stat(&trash::stat_fd(&file)?) != facts {
        return Err("The copied file changed during inspection".into());
    }
    let mut hash = Sha256::new();
    let mut bytes = vec![0_u8; 65536];
    let mut read = 0_u64;
    loop {
        budget.check()?;
        let remaining = (facts.size.max(0) as u64).saturating_sub(read);
        let limit = bytes.len().min(remaining.saturating_add(1) as usize);
        let count = file.read(&mut bytes[..limit]).map_err(message)?;
        if count == 0 {
            break;
        }
        read = read.saturating_add(count as u64);
        if read > facts.size.max(0) as u64 {
            return Err("The copied file grew during inspection".into());
        }
        hash.update(&bytes[..count]);
    }
    if read != facts.size.max(0) as u64 || Facts::from_stat(&trash::stat_fd(&file)?) != facts {
        return Err("The copied file changed during inspection".into());
    }
    Ok(hash.finalize().into())
}
pub(super) fn link_hash(parent: &File, name: &str) -> JobResult<[u8; 32]> {
    let name = CString::new(name).map_err(message)?;
    let mut bytes = [0_u8; 4097];
    let length = unsafe {
        libc::readlinkat(
            parent.as_raw_fd(),
            name.as_ptr(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if length < 0 || length as usize == bytes.len() {
        return Err("The copied link cannot be inspected safely".into());
    }
    Ok(Sha256::digest(&bytes[..length as usize]).into())
}
