use super::{
    Command, Duration, Instant, PathBuf, PermissionsExt, Read, Result, Stdio, Write, env, fs,
    thread,
};
pub(super) fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let path = PathBuf::from(name);
        return path.is_file().then_some(path);
    }
    for directory in env::split_paths(&env::var_os("PATH")?) {
        let path = directory.join(name);
        if path.is_file() && fs::metadata(&path).ok()?.permissions().mode() & 0o111 != 0 {
            return Some(path);
        }
    }
    None
}

fn spawn(argv: &[&str], input: Option<&str>) -> Result<std::process::Child> {
    let binary = argv.first().ok_or("Missing command")?;
    let path = which(binary).ok_or_else(|| format!("{binary} is not installed"))?;
    Command::new(&path)
        .args(&argv[1..])
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())
}
pub(super) fn command(argv: &[&str], input: Option<&str>, seconds: u64) -> Result<String> {
    let binary = argv.first().ok_or("Missing command")?;

    let mut child = spawn(argv, input)?;
    let mut stdout = child.stdout.take().ok_or("Missing stdout")?;
    let mut stderr = child.stderr.take().ok_or("Missing stderr")?;
    let out = thread::spawn(move || {
        let mut data = Vec::new();
        stdout.read_to_end(&mut data).map(|_| data)
    });
    let err = thread::spawn(move || {
        let mut data = Vec::new();
        stderr.read_to_end(&mut data).map(|_| data)
    });
    write_input(&mut child, input)?;
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            let output = String::from_utf8_lossy(
                &out.join()
                    .map_err(|_| "Output reader failed")?
                    .map_err(|e| e.to_string())?,
            )
            .to_string();
            let diagnostic = String::from_utf8_lossy(
                &err.join()
                    .map_err(|_| "Error reader failed")?
                    .map_err(|e| e.to_string())?,
            )
            .to_string();
            if status.success() {
                return Ok(output);
            }
            let line = if diagnostic.is_empty() {
                &output
            } else {
                &diagnostic
            };
            let error = line
                .lines()
                .last()
                .map(|s| s.chars().take(240).collect())
                .unwrap_or_else(|| format!("{binary} failed"));
            return Err(error);
        }
        thread::sleep(Duration::from_millis(15));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = out.join();
    let _ = err.join();
    Err(format!("{binary} did not respond"))
}
fn write_input(child: &mut std::process::Child, input: Option<&str>) -> Result<()> {
    if let Some(input) = input {
        child
            .stdin
            .take()
            .ok_or("Missing stdin")?
            .write_all(input.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
