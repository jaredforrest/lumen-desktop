use super::{
    Archive, AsRawFd, DirBuilderExt, File, MAX_BYTES, MAX_VERSIONS,
    OpenOptions, OpenOptionsExt, Path, PathBuf, Read, Result, Store, Zeroizing, atomic, decode,
    err, fs, private,
};

fn open_directory(path: &Path, create: bool) -> Result<Option<File>> {
    match fs::symlink_metadata(path) {
        Ok(info) => {
            if !info.is_dir() {
                return Err(err("history path is not a private directory"));
            }
            private(&info)?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !create => {
            return Ok(None);
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => fs::DirBuilder::new()
            .mode(0o700)
            .create(path)
            .map_err(err)?,
        Err(error) => return Err(err(error)),
    }
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(0o200000 | 0o400000)
        .open(path)
        .map_err(err)?;
    private(&directory.metadata().map_err(err)?)?;
    Ok(Some(directory))
}

fn acquire_lock(anchored: &Path) -> Result<File> {
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(0o400000 | 0o4000)
        .open(anchored.join("lock"))
        .map_err(err)?;
    let info = lock.metadata().map_err(err)?;
    private(&info)?;
    if !info.is_file() {
        return Err(err("history lock is not regular"));
    }
    lock.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => {
            err("another history operation is active; retry after it finishes")
        }
        std::fs::TryLockError::Error(error) => {
            err(format!("history locking is unavailable: {error}"))
        }
    })?;
    Ok(lock)
}

fn load(
    output: &atomic::CapturedOutput,
    provider: &str,
    document_name: &str,
    password: Option<&str>,
) -> Result<(Archive, bool)> {
    let (archive, protected) = match OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000)
        .open(output.path())
    {
        Ok(mut file) => {
            let info = file.metadata().map_err(err)?;
            private(&info)?;
            if !info.is_file() || info.len() > MAX_BYTES as u64 {
                return Err(err("history archive is unsupported or exceeds 32 MiB"));
            }
            let mut bytes = Vec::new();
            file.by_ref()
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(err)?;
            if bytes.len() > MAX_BYTES {
                return Err(err("history archive grew beyond 32 MiB"));
            }
            let (plain, protected) = decode(bytes, password)?;
            let archive: Archive = serde_json::from_slice(&plain)
                .map_err(|_| err("history archive is damaged or unsupported"))?;
            (archive, protected)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
            Archive {
                schema: 1,
                provider: provider.into(),
                document: document_name.into(),
                versions: Vec::new(),
            },
            false,
        ),
        Err(error) => return Err(err(error)),
    };
    Ok((archive, protected))
}

fn validate(archive: &Archive, provider: &str, document_name: &str) -> Result<()> {
    if archive.schema != 1
        || archive.provider != provider
        || archive.document != document_name
        || archive.versions.len() > MAX_VERSIONS
    {
        return Err(err(
            "history belongs to a different document/provider or unsupported schema",
        ));
    }
    for (index, version) in archive.versions.iter().enumerate() {
        if version.id.is_empty()
            || version.id.len() > 100
            || !version
                .id
                .bytes()
                .all(|ch| ch.is_ascii_hexdigit() || ch == b'-')
            || archive.versions[..index]
                .iter()
                .any(|other| other.id == version.id)
        {
            return Err(err("history version identities are invalid"));
        }
    }
    Ok(())
}

impl Store {
    pub fn open(
        path: &Path,
        provider: &str,
        password: Option<&str>,
        create: bool,
    ) -> Result<Option<Self>> {
        if !fs::symlink_metadata(path).map_err(err)?.is_file() {
            return Err(err(
                "history requires a regular saved document, not an alias or special file",
            ));
        }
        let document = fs::canonicalize(path).map_err(err)?;
        let document_name = document
            .to_str()
            .ok_or_else(|| err("history requires a UTF-8 saved document path"))?;
        let mut name = std::ffi::OsString::from(".");
        name.push(
            document
                .file_name()
                .ok_or_else(|| err("document filename unavailable"))?,
        );
        name.push(".lumen-history");
        let path = document.with_file_name(name);
        let Some(directory) = open_directory(&path, create)? else {
            return Ok(None);
        };
        let anchored = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()));
        let lock = acquire_lock(&anchored)?;
        let output = atomic::capture_output(&anchored.join("archive"))?;
        let (archive, protected) = load(&output, provider, document_name, password)?;
        validate(&archive, provider, document_name)?;
        Ok(Some(Self {
            path,
            directory,
            _lock: lock,
            output,
            archive,
            key: password
                .filter(|key| !key.is_empty())
                .map(|key| Zeroizing::new(key.to_string())),
            protected,
        }))
    }
}
