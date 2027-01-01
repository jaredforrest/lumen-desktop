use super::*;

pub(super) fn bus() -> Result<(tempfile::TempDir, PathBuf)> {
    let private = tempfile::tempdir()?;
    let config = private.path().join("bus.conf");
    fs::write(
        &config,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy user=\"{}\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            private.path().display(),
            unsafe { libc::getuid() }
        ),
    )?;
    Ok((private, config))
}

use files_session::private_environment;
pub(super) fn outer(options: &Options) -> Result<()> {
    let (private, config) = sandbox::bus()?;
    let mut command = Command::new("timeout");
    command
        .arg(
            if options.history || options.selection || options.split_panes {
                "300s"
            } else {
                "120s"
            },
        )
        .arg("dbus-run-session")
        .arg(format!("--config-file={}", config.display()))
        .arg("--")
        .arg(env::current_exe()?)
        .arg("--inside");
    command
        .arg("--output")
        .arg(&options.output)
        .arg("--launcher")
        .arg(&options.launcher)
        .arg("--sway")
        .arg(&options.sway)
        .arg("--pointer-tool")
        .arg(&options.pointer);
    command
        .env_clear()
        .envs(private_environment(private.path()));
    if options.effects {
        command.arg("--effects");
    }
    if options.history {
        command.arg("--history");
    }
    if options.split_panes {
        command.arg("--split-panes");
    }
    if options.selection {
        command.arg("--selection").arg("--lock-client").arg(
            options
                .lock_client
                .as_ref()
                .ok_or("Selection lock client missing")?,
        );
        if !options.views.is_empty() {
            command.arg("--views").args(&options.views);
        }
    }
    let status = command.status()?;
    require(
        status.success(),
        &format!("Private Files layout fixture exited {status}"),
    )
}
