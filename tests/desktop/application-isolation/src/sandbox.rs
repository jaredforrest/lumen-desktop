use super::*;
#[derive(Default)]
pub(super) struct Policy {
    pub software: bool,
    pub pty: bool,
    pub ssh: bool,
}

pub(super) fn run_with_environment(
    source: &Path,
    output: &Path,
    command: &[OsString],
    policy: Policy,
    environment: impl IntoIterator<Item = (OsString, OsString)>,
) -> Result<i32> {
    let Policy { software, pty, ssh } = policy;
    if command.is_empty() {
        return Err(malformed("A fixture command is required"));
    }
    let (source, output) = validate(source, output)?;
    let etc = tempfile::tempdir()?;
    if ssh && !pty {
        return Err(malformed("SSH fixture requires private PTY policy"));
    }
    write_etc(etc.path(), ssh)?;
    let device = if software {
        Some(software_device()?)
    } else {
        None
    };
    let mut bwrap = Command::new(env!("LUMEN_BWRAP"));
    mount_source(&mut bwrap, &source, &output, pty, &device);
    mount_private_dirs(&mut bwrap);
    bind_config(&mut bwrap, etc.path(), ssh);
    for (key, value) in runtime_environment(environment) {
        bwrap.arg("--setenv").arg(key).arg(value);
    }
    bwrap.args(["--chdir", "/source", "--"]);
    if let Some((_, identity)) = &device {
        bwrap
            .arg(env::current_exe()?)
            .arg("inside-graphics")
            .arg(identity.dev.to_string())
            .arg(identity.ino.to_string())
            .arg(identity.rdev.to_string())
            .arg("--");
    }
    bwrap.args(command);
    let status = bwrap.status()?;
    Ok(status.code().unwrap_or(128))
}

pub(super) fn run(
    source: &Path,
    output: &Path,
    command: &[OsString],
    policy: Policy,
) -> Result<i32> {
    run_with_environment(source, output, command, policy, env::vars_os())
}

fn mount_source(
    bwrap: &mut Command,
    source: &Path,
    output: &Path,
    pty: bool,
    device: &Option<(File, DeviceIdentity)>,
) {
    bwrap.args([
        "--unshare-all",
        "--as-pid-1",
        "--die-with-parent",
        "--hostname",
        "fixture",
        "--cap-drop",
        "ALL",
        "--clearenv",
    ]);
    bwrap.args([
        "--size",
        "2147483648",
        "--tmpfs",
        "/",
        "--chmod",
        "0755",
        "/",
    ]);
    bwrap.arg("--ro-bind").arg("/nix/store").arg("/nix/store");
    bwrap.arg("--ro-bind").arg(source).arg("/source");
    bwrap.arg("--bind").arg(output).arg("/artifacts");
    bwrap.args(["--dir", "/etc", "--dir", "/sys", "--dev", "/dev"]);
    if !pty {
        bwrap.args(["--tmpfs", "/dev/pts"]);
    }
    if let Some((file, _)) = device {
        bwrap
            .arg("--dev-bind")
            .arg(format!("/proc/self/fd/{}", file.as_raw_fd()))
            .arg("/dev/udmabuf");
    }
}
fn mount_private_dirs(bwrap: &mut Command) {
    bwrap.args([
        "--size",
        "268435456",
        "--tmpfs",
        "/dev/shm",
        "--chmod",
        "1777",
        "/dev/shm",
    ]);
    bwrap.args([
        "--proc",
        "/proc",
        "--size",
        "2147483648",
        "--tmpfs",
        "/tmp",
        "--chmod",
        "1777",
        "/tmp",
    ]);
    bwrap.args([
        "--tmpfs",
        "/run",
        "--dir",
        "/run/fixture",
        "--chmod",
        "0700",
        "/run/fixture",
    ]);
    bwrap.args([
        "--tmpfs",
        "/home",
        "--dir",
        "/home/fixture",
        "--chmod",
        "0700",
        "/home/fixture",
    ]);
    for name in [
        ".config",
        ".local",
        ".local/share",
        ".local/state",
        ".cache",
    ] {
        let path = format!("/home/fixture/{name}");
        bwrap.args(["--dir", &path, "--chmod", "0700", &path]);
    }
}
fn bind_config(bwrap: &mut Command, etc: &Path, ssh: bool) {
    for name in [
        "passwd",
        "group",
        "hosts",
        "nsswitch.conf",
        "resolv.conf",
        "machine-id",
    ] {
        bwrap
            .arg("--ro-bind")
            .arg(etc.join(name))
            .arg(format!("/etc/{name}"));
    }
    if ssh {
        bwrap
            .arg("--ro-bind")
            .arg(etc.join("shadow"))
            .arg("/etc/shadow");
    }
}
