use super::{Command, Duration, Instant, PathBuf, Result, Stdio, Write, env, io, thread};
pub(super) fn secret_tool() -> Result<PathBuf> {
    for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let candidate = directory.join("secret-tool");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("secret-tool is unavailable. Install the desktop integration before setup.".into())
}

pub(super) fn prompt(label: &str) -> Result<String> {
    print!("{label}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    Ok(answer.trim().to_string())
}

fn hidden_prompt(label: &str) -> Result<String> {
    print!("{label}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let fd = libc::STDIN_FILENO;
    let mut old = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: tcgetattr receives a writable termios slot for the standard input terminal.
    if unsafe { libc::tcgetattr(fd, old.as_mut_ptr()) } != 0 {
        return Err("A local terminal is required".into());
    }
    // SAFETY: The preceding error branch returns unless tcgetattr initialized old.
    let old = unsafe { old.assume_init() };
    let mut hidden = old;
    hidden.c_lflag &= !libc::ECHO;
    // SAFETY: hidden is a live copy of the saved terminal attributes with echo disabled.
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &hidden) } != 0 {
        return Err("Could not hide password input".into());
    }
    let answer = prompt("");
    // SAFETY: The original termios value remains live through synchronous restoration.
    unsafe {
        libc::tcsetattr(fd, libc::TCSANOW, &old);
    }
    println!();
    answer
}

pub(super) fn save_password_with(username: &str, password: &str, quiet: bool) -> Result<()> {
    let tool = secret_tool()?;
    if password.is_empty() || password.contains(['\n', '\r']) {
        return Err("An app-specific password is required".into());
    }
    let mut child = Command::new(tool)
        .args([
            "store",
            "--label=Lumen Desktop iCloud",
            "service",
            "lumen-desktop-icloud",
            "account",
            username,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not save the app password in the unlocked desktop keyring")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(password.as_bytes())
            .map_err(|_| "Could not save the app password in the unlocked desktop keyring")?;
    }
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                if !quiet {
                    println!(
                        "Password received and saved to the desktop keyring. iCloud sign-in still needs to be verified."
                    );
                }
                return Ok(());
            }
            Ok(Some(_)) | Err(_) => {
                return Err(
                    "Could not save the app password in the unlocked desktop keyring".into(),
                );
            }
            Ok(None) if start.elapsed() < Duration::from_secs(60) => {
                thread::sleep(Duration::from_millis(50))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    "Could not save the app password in the unlocked desktop keyring".into(),
                );
            }
        }
    }
}

pub(super) fn save_password(username: &str) -> Result<()> {
    println!(
        "Copy a Lumen app-specific password from Bitwarden, then paste with Ctrl+Shift+V.\nThe password prompt shows \
            no characters or dots. Paste once, then press Enter."
    );
    let password = hidden_prompt("App-specific password (hidden): ")?;
    save_password_with(username, &password, false)
}
