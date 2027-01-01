use super::*;
pub(super) fn configure(
    output: &Path,
    dispatcher: &Path,
) -> Result<(PathBuf, PathBuf, Vec<String>, RuntimeLease)> {
    let proof = shell_proof(dispatcher)?;
    fs::write(
        output.join("execution-shell-proof.json"),
        format!("{}\n", serde_json::to_string_pretty(&proof)?),
    )?;
    let config = output.join("speech-config");
    fs::create_dir(&config)?;
    fs::create_dir(config.join("modules"))?;
    let logs = output.join("speech-logs");
    fs::create_dir(&logs)?;
    let modules = output.join("speech-modules");
    fs::create_dir(&modules)?;
    symlink(
        dispatcher.join("libexec/speech-dispatcher-modules/sd_generic"),
        modules.join("sd_generic"),
    )?;
    let (socket, runtime) = socket_lease(&output)?;
    let protocol = output.join("speech-protocol.log");
    let empty_bin = output.join("speech-empty-bin");
    fs::create_dir(&empty_bin)?;
    fs::write(
        config.join("modules/observer.conf"),
        format!(
            "Debug 1\nGenericExecuteSynth \"{} '$DATA'\"\nAddVoice \"en\" \"MALE1\" \"observer\"\nDefaultVoice \
                \"observer\"\nGenericDefaultCharset \"UTF-8\"\nGenericLanguage \"en\" \"en\" \"UTF-8\"\n",
            env!("LUMEN_TRUE")
        ),
    )?;
    fs::write(
        config.join("speechd.conf"),
        format!(
            "CommunicationMethod \"unix_socket\"\nSocketPath \"{}\"\nLogLevel 5\nLogDir \"{}\"\nCustomLogFile \
                \"protocol\" \"{}\"\nAddModule \"observer\" \"sd_generic\" \"observer.conf\"\nDefaultModule \
                \"observer\"\nDefaultLanguage \"en\"\nDisableAutoSpawn\n",
            socket.display(),
            logs.display(),
            protocol.display()
        ),
    )?;
    let command = vec![
        dispatcher
            .join("bin/speech-dispatcher")
            .display()
            .to_string(),
        "--run-single".into(),
        format!("--config-dir={}", config.display()),
        format!("--module-dir={}", modules.display()),
        format!("--socket-path={}", socket.display()),
        format!("--pid-file={}", output.join("speech.pid").display()),
        "--timeout=0".into(),
    ];
    Ok((socket, protocol, command, runtime))
}

pub(super) fn retire_runtime(value: &Value) -> Result<()> {
    let path = leased_path(&value)?;
    let info = match fs::symlink_metadata(path) {
        Ok(info) => info,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    verify_lease(&value, &info)?;
    let endpoint = path.join("speech.sock");
    if fs::symlink_metadata(&endpoint).is_ok_and(|metadata| metadata.file_type().is_socket()) {
        fs::remove_file(endpoint)?;
    }
    fs::remove_dir(path)?;
    Ok(())
}

pub(super) fn retire(root: &Path) -> Result<()> {
    let lease = root.join("speech-runtime.json");
    if lease.exists() {
        retire_runtime(&serde_json::from_slice(&fs::read(&lease)?)?)?;
    }
    let socket = root.join("speech.sock");
    if fs::symlink_metadata(&socket).is_ok_and(|info| info.file_type().is_socket()) {
        fs::remove_file(socket)?;
    }
    let module = root.join("speech-modules/sd_generic");
    if module.is_symlink() {
        fs::remove_file(module)?;
    }
    Ok(())
}

fn socket_lease(output: &Path) -> Result<(PathBuf, RuntimeLease)> {
    // sockaddr_un has a 107-byte pathname limit on Linux. Artifact paths are
    // intentionally unrestricted; keep the live endpoint in an owned short lease.
    let runtime = tempfile::Builder::new()
        .prefix("lumen-speech-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")?;
    let socket = runtime.path().join("speech.sock");
    let runtime = RuntimeLease::adopt(runtime)?;
    fs::write(
        output.join("speech-runtime.json"),
        serde_json::to_vec_pretty(&runtime.identity)?,
    )?;
    Ok((socket, runtime))
}
fn leased_path(value: &Value) -> Result<&Path> {
    let path = Path::new(
        value["path"]
            .as_str()
            .ok_or("Missing speech runtime path")?,
    );
    if path.parent() != Some(Path::new("/tmp"))
        || !path
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b"lumen-speech-"))
    {
        return Err(fail("Invalid speech runtime lease path"));
    }
    Ok(path)
}
fn verify_lease(value: &Value, info: &fs::Metadata) -> Result<()> {
    if !info.is_dir()
        || info.dev() != value["device"].as_u64().ok_or("Missing runtime device")?
        || info.ino() != value["inode"].as_u64().ok_or("Missing runtime inode")?
        || u64::from(info.uid()) != value["uid"].as_u64().ok_or("Missing runtime uid")?
        // SAFETY: geteuid takes no arguments and reports the effective owner for this check.
        || info.uid() != unsafe { libc::geteuid() }
        || info.mode() & 0o777 != 0o700
    {
        return Err(fail("Speech runtime lease identity changed"));
    }
    Ok(())
}
