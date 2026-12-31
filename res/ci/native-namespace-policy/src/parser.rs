use super::{Command, Duration, Stdio, Write};
pub struct ProcessResult {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn execute_with<F>(
    parser: &str,
    operation: &str,
    text: &str,
    mut process: F,
) -> Result<String, String>
where
    F: FnMut(&[String], &str) -> Result<ProcessResult, String>,
{
    let args = [
        "--non-interactive".to_owned(),
        parser.to_owned(),
        operation.to_owned(),
    ];
    let output = process(&args, text)?;
    if output.status != 0 {
        return Err(format!(
            "Namespace policy {operation} failed ({}): {}",
            output.status, output.stderr
        ));
    }
    if !output.stderr.is_empty() {
        return Err(format!(
            "Namespace policy parser emitted a diagnostic: {}",
            output.stderr
        ));
    }
    Ok(output.stdout)
}

fn command(
    program: &str,
    args: &[String],
    input: Option<&str>,
    timeout: Duration,
) -> Result<ProcessResult, String> {
    // Bound the entire process group, including helpers that inherit stdout.
    let mut child = Command::new(option_env!("LUMEN_TIMEOUT_BIN").unwrap_or("timeout"))
        .args([
            "--kill-after=1s",
            &format!("{}s", timeout.as_secs()),
            program,
        ])
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(input) = input {
        let mut stdin = child.stdin.take().ok_or("Parser stdin is unavailable")?;
        stdin
            .write_all(input.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if matches!(output.status.code(), Some(124 | 137)) {
        return Err(format!(
            "Namespace policy command timed out after {} seconds",
            timeout.as_secs()
        ));
    }
    Ok(ProcessResult {
        status: output.status.code().unwrap_or(1),
        stdout: String::from_utf8(output.stdout).map_err(|_| "Invalid parser output")?,
        stderr: String::from_utf8(output.stderr).map_err(|_| "Invalid parser diagnostic")?,
    })
}

pub(super) fn execute(parser: &str, operation: &str, text: &str) -> Result<(), String> {
    let stdout = execute_with(parser, operation, text, |args, input| {
        command("sudo", args, Some(input), Duration::from_secs(20))
    })?;
    if !stdout.is_empty() {
        print!("{stdout}");
    }
    Ok(())
}

pub fn loaded_from_output(name: &str, output: &str) -> Result<bool, String> {
    let matches = output
        .lines()
        .filter(|line| line.starts_with(&format!("{name} (")))
        .count();
    if matches > 1 {
        return Err("Ambiguous test profile identity".into());
    }
    Ok(matches == 1)
}

pub(super) fn profile_loaded(name: &str) -> Result<bool, String> {
    let args = [
        "--non-interactive".to_owned(),
        "/usr/bin/cat".to_owned(),
        "/sys/kernel/security/apparmor/profiles".to_owned(),
    ];
    let output = command("sudo", &args, None, Duration::from_secs(5))?;
    if output.status != 0 || !output.stderr.is_empty() {
        return Err(format!(
            "Unable to inspect loaded profiles: {}",
            output.stderr
        ));
    }
    loaded_from_output(name, &output.stdout)
}
