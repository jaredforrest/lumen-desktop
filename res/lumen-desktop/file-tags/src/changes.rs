use super::{
    ATTRIBUTE, AsRawFd, CString, File, FromRawFd, MAX_RAW, Path, Result, Value, cpath,
    expected_identity, json, missing, path, projection, read_raw_fd, read_raw_path, unsupported,
    validate,
};
pub(super) fn open_item(path: &Path) -> Result<File> {
    let path = cpath(path)?;
    let fd = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
        )
    };
    if fd < 0 {
        return Err(format!(
            "Colour tags require an accessible regular file or folder without following links: {}",
            std::io::Error::last_os_error()
        ));
    }
    let file = unsafe { File::from_raw_fd(fd) };
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(file.as_raw_fd(), &mut info) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if info.st_mode & libc::S_IFMT != libc::S_IFREG && info.st_mode & libc::S_IFMT != libc::S_IFDIR
    {
        return Err(
            "Colour tags can be stored on regular files and folders, without following links"
                .into(),
        );
    }
    Ok(file)
}

pub(super) fn write_tags(request: &Value) -> Result<Value> {
    let ids = validate(&request["tags"])?;
    let file = open_item(path(request, "path")?)?;
    if let Some((dev, ino)) = expected_identity(&request["identity"])? {
        let mut info: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(file.as_raw_fd(), &mut info) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if (info.st_dev, info.st_ino) != (dev, ino) {
            return Err(
                "This item changed while its tags were being edited; reopen Colour Tags".into(),
            );
        }
    }
    let attribute = CString::new(ATTRIBUTE).unwrap();
    if ids.is_empty() {
        if unsafe { libc::fremovexattr(file.as_raw_fd(), attribute.as_ptr()) } != 0 {
            let error = std::io::Error::last_os_error();
            if !error.raw_os_error().is_some_and(missing) {
                return Err(format!(
                    "This filesystem or item cannot save colour tags: {error}"
                ));
            }
        }
    } else {
        let raw = json!({"version":1,"tags":ids}).to_string();
        if unsafe {
            libc::fsetxattr(
                file.as_raw_fd(),
                attribute.as_ptr(),
                raw.as_ptr().cast(),
                raw.len(),
                0,
            )
        } != 0
        {
            return Err(format!(
                "This filesystem or item cannot save colour tags: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(projection(read_raw_fd(&file)))
}

pub(super) fn copy_tags(request: &Value) -> Result<Value> {
    let source = path(request, "source")?;
    let destination = path(request, "destination")?;
    let raw = match read_raw_path(source) {
        Ok(None) => return Ok(json!({"ok":true})),
        Ok(Some(raw)) => raw,
        Err(error) if error.raw_os_error().is_some_and(unsupported) => {
            return Ok(json!({"ok":true}));
        }
        Err(error) if error.raw_os_error() == Some(libc::ERANGE) => {
            return Err("Tag metadata exceeds its size limit".into());
        }
        Err(error) => return Err(error.to_string()),
    };
    if raw.len() > MAX_RAW {
        return Err("Tag metadata exceeds its size limit".into());
    }
    let destination = cpath(destination)?;
    let attribute = CString::new(ATTRIBUTE).unwrap();
    if unsafe {
        libc::lsetxattr(
            destination.as_ptr(),
            attribute.as_ptr(),
            raw.as_ptr().cast(),
            raw.len(),
            0,
        )
    } != 0
    {
        return Err(format!(
            "Destination cannot preserve colour tags; source data was kept: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(json!({"ok":true}))
}
