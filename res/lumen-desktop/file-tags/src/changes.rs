use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use super::{
    ATTRIBUTE, AsRawFd, File, MAX_RAW, Path, Result, Value, cpath, expected_identity,
    json, missing, path, projection, read_raw_fd, read_raw_path, unsupported, validate,
};
pub(super) fn open_item(path: &Path) -> Result<File> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|error| format!(
            "Colour tags require an accessible regular file or folder without following links: {error}"
        ))?;
    let info = file.metadata().map_err(|error| error.to_string())?;
    if !info.is_file() && !info.is_dir() {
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
        let info = file.metadata().map_err(|error| error.to_string())?;
        if (info.dev(), info.ino()) != (dev, ino) {
            return Err(
                "This item changed while its tags were being edited; reopen Colour Tags".into(),
            );
        }
    }
    let attribute = ATTRIBUTE;
    if ids.is_empty() {
        // SAFETY: The open File keeps the fd valid and ATTRIBUTE is a static C string.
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
        // SAFETY: The fd and attribute remain live and raw exposes exactly raw.len() bytes.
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
    let attribute = ATTRIBUTE;
    // SAFETY: Both names are terminated and raw stays readable for the supplied length.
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
