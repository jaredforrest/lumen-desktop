//! Private session daemon. Callers choose the input and process group policy.
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

pub(super) fn daemon<K: AsRef<OsStr>, V: AsRef<OsStr>>(
    executable: impl AsRef<OsStr>,
    config: &Path,
    environment: impl IntoIterator<Item = (K, V)>,
) -> Command {
    let mut command = Command::new(executable);
    command
        .args(["--nofork", "--print-address=1"])
        .arg(format!("--config-file={}", config.display()))
        .env_clear()
        .envs(environment)
        .stdout(Stdio::piped());
    command
}
