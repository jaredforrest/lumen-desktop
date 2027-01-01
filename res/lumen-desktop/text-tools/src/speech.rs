use super::{
    OpenOptions, OpenOptionsExt, PathBuf, Result, SystemTime, UNIX_EPOCH, Value, Write, env, fs,
    json, language, output, runtime, signal_stop, text,
};
pub(super) fn stop(unit: &str) {
    let _ = output("systemctl", &["--user", "stop", unit], 8);
}
pub(super) fn speak(data: &Value) -> Result<Value> {
    let content = text(data)?;
    stop("lumen-text-speech.service");
    let speech_language = language(data["language"].as_str())?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let path = runtime()?.join(format!("lumen-speech-{}-{unique}.txt", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| e.to_string())?
        .write_all(content.as_bytes())
        .map_err(|e| e.to_string())?;
    let result = output(
        "systemd-run",
        &[
            "--user",
            "--collect",
            "--quiet",
            "--unit=lumen-text-speech",
            "--property=RuntimeMaxSec=600",
            &format!("--setenv=PATH={}", env::var("PATH").unwrap_or_default()),
            env::current_exe()
                .map_err(|e| e.to_string())?
                .to_str()
                .ok_or("Invalid executable path")?,
            "speech-worker",
            path.to_str().ok_or("Invalid speech path")?,
            speech_language,
        ],
        5,
    );
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result?;
    Ok(json!({"ok":true}))
}
pub(super) fn worker(args: &[String]) -> Result<Option<Value>> {
    // SAFETY: signal_stop has the C signal ABI and only writes a static atomic flag.
    unsafe {
        libc::signal(
            libc::SIGTERM,
            signal_stop as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGINT, signal_stop as *const () as libc::sighandler_t);
    }
    let path = args
        .get(2)
        .ok_or("Missing speech file".to_owned())
        .map(PathBuf::from);
    path.and_then(|path| {
        let voice = if language(args.get(3).map(String::as_str))? == "en_GB" {
            "en-gb"
        } else {
            "en-us"
        };
        let result = output(
            "espeak-ng",
            &["-v", voice, "-f", path.to_str().ok_or("Invalid path")?],
            600,
        );
        let _ = fs::remove_file(path);
        result.map(|_| None)
    })
}
