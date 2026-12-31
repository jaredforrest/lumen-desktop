use super::{
    AsRawFd, AtomicBool, CString, File, ImageEncoder, MetadataExt, OpenOptions, OpenOptionsExt,
    OsStrExt, Path, PathBuf, RgbaImage, Unavailable, Value, Write, canceled, fs, json, local_uri,
    unavailable,
};
pub(super) fn destination(value: &Value) -> Result<PathBuf, Unavailable> {
    let raw = value
        .as_str()
        .filter(|raw| !raw.is_empty() && raw.len() <= 8192 && !raw.contains('\0'))
        .ok_or_else(|| unavailable("invalid_request", "Choose a new PNG destination"))?;
    let path = if raw.starts_with("file:") {
        local_uri(raw)
            .map_err(|_| unavailable("invalid_request", "Choose a local PNG destination"))?
    } else {
        PathBuf::from(raw)
    };
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("png"))
        || path.file_name().is_none()
    {
        return Err(unavailable(
            "invalid_request",
            "Save the annotated copy as a new PNG",
        ));
    }
    Ok(path)
}
fn encode(image: &RgbaImage, temp_path: &Path) -> Result<File, Unavailable> {
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&temp_path)
        .map_err(|_| {
            unavailable(
                "permission_denied",
                "Permission to save in that folder was denied",
            )
        })?;
    image::codecs::png::PngEncoder::new(&mut output)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ColorType::Rgba8.into(),
        )
        .map_err(|_| unavailable("provider_failure", "Image export failed"))?;
    output
        .flush()
        .and_then(|_| output.sync_all())
        .map_err(|_| unavailable("provider_failure", "Image export failed"))?;
    Ok(output)
}
fn link(directory: &File, temporary: &str, name: &std::ffi::OsStr) -> Result<(), Unavailable> {
    let source = CString::new(temporary.as_bytes())
        .map_err(|_| unavailable("provider_failure", "Invalid staging filename"))?;
    let destination = CString::new(name.as_bytes())
        .map_err(|_| unavailable("invalid_request", "Choose a new PNG destination"))?;
    // SAFETY: both file names are NUL-free and both descriptors refer to the same verified directory.
    let linked = unsafe {
        libc::linkat(
            directory.as_raw_fd(),
            source.as_ptr(),
            directory.as_raw_fd(),
            destination.as_ptr(),
            0,
        )
    };
    if linked != 0 {
        let error = std::io::Error::last_os_error();
        return Err(if error.kind() == std::io::ErrorKind::AlreadyExists {
            unavailable(
                "target_exists",
                "That filename already exists; choose a new name",
            )
        } else {
            unavailable(
                "permission_denied",
                "Permission to save in that folder was denied",
            )
        });
    }
    Ok(())
}
fn verify(directory: &File, requested: &Path, parent: &Path) -> Result<(), Unavailable> {
    let now = fs::canonicalize(requested).map_err(|_| {
        unavailable(
            "destination_changed",
            "The destination folder changed; choose it again",
        )
    })?;
    let info = fs::metadata(&now).map_err(|_| {
        unavailable(
            "destination_changed",
            "The destination folder changed; choose it again",
        )
    })?;
    let opened = directory.metadata().map_err(|_| {
        unavailable(
            "destination_changed",
            "The destination folder changed; choose it again",
        )
    })?;
    if now != parent || info.dev() != opened.dev() || info.ino() != opened.ino() {
        return Err(unavailable(
            "destination_changed",
            "The destination folder changed; choose it again",
        ));
    }
    Ok(())
}
pub(super) fn publish(
    image: &RgbaImage,
    target: &Path,
    original: &Path,
    cancel: &AtomicBool,
    validate: &impl Fn() -> Result<(), Unavailable>,
) -> Result<Value, Unavailable> {
    canceled(cancel)?;
    validate()?;
    let (requested, parent, directory) = open_directory(target)?;
    let name = target.file_name()
        .ok_or_else(|| unavailable("invalid_request", "Choose a new PNG destination"))?;
    if parent.join(name) == fs::canonicalize(original).unwrap_or_else(|_| original.to_path_buf()) {
        return Err(unavailable(
            "target_exists",
            "Choose a different filename; the original is never overwritten",
        ));
    }
    let mut random = [0_u8; 16];
    getrandom::fill(&mut random)
        .map_err(|_| unavailable("provider_failure", "Image export unavailable"))?;
    let temporary = format!(".lumen-markup-{}.png", hex::encode(random));
    let temp_path = parent.join(&temporary);
    let result = (|| {
        let _output = encode(image, &temp_path)?;
        canceled(cancel)?;
        validate()?;
        verify(&directory, requested, &parent)?;
        link(&directory, &temporary, name)?;
        let warning = if directory.sync_all().is_ok() {
            ""
        } else {
            "The copy was saved, but the folder could not acknowledge durable storage"
        };
        Ok(
            json!({"saved":true,"path":parent.join(name),"message":"Saved annotated copy","warning":warning}),
        )
    })();
    let _ = fs::remove_file(temp_path);
    result
}
fn open_directory(target: &Path) -> Result<(&Path, PathBuf, File), Unavailable> {
    let requested = target.parent().ok_or_else(|| {
        unavailable(
            "destination_unavailable",
            "The destination folder is unavailable; choose another folder",
        )
    })?;
    let parent = fs::canonicalize(requested).map_err(|_| {
        unavailable(
            "destination_unavailable",
            "The destination folder is unavailable; choose another folder",
        )
    })?;
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&parent)
        .map_err(|_| {
            unavailable(
                "destination_unavailable",
                "The destination folder is unavailable; choose another folder",
            )
        })?;
    Ok((requested, parent, directory))
}
