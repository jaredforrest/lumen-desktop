use super::*;
fn environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    ensure(output.status.success(), "Launcher environment failed")?;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for part in output.stdout.split(|v| *v == 0) {
        if let Some(index) = part.iter().position(|v| *v == b'=') {
            values.insert(
                String::from_utf8(part[..index].to_vec())?,
                String::from_utf8(part[index + 1..].to_vec())?,
            );
        }
    }
    Ok(values)
}
fn dependencies(o: &Options, executable: &Path) -> Vec<PathBuf> {
    let mut dependencies = vec![executable.to_owned()];
    for (name, path) in &o.tools {
        if path.is_file() {
            dependencies.push(path.clone());
        } else {
            for relative in match name.as_str() {
                "audio" => vec!["bin/pulseaudio", "bin/pactl"],
                "remmina" => vec!["bin/remmina"],
                "wayvnc" => vec!["bin/wayvnc"],
                "tls" => vec!["bin/openssl"],
                "at-spi-prefix" => vec!["libexec/at-spi-bus-launcher", "libexec/at-spi2-registryd"],
                "keyring" => vec!["bin/gnome-keyring-daemon"],
                "openssh" => vec!["bin/sshd", "bin/ssh-keygen"],
                "rdp" => vec!["bin/freerdp-shadow-cli", "bin/winpr-hash"],
                "xserver" => vec!["bin/Xvfb"],
                "xrdp" => vec!["bin/xrdp", "bin/xrdp-chansrv", "bin/xrdp-keygen"],
                "x11vnc" => vec!["bin/x11vnc"],
                _ => vec![],
            } {
                dependencies.push(path.join(relative));
            }
        }
    }
    dependencies
}
pub fn outer(o: &Options) -> Result<()> {
    ensure(!o.output.exists(), "Fresh artifact directory required")?;
    fs::create_dir_all(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let output = o.output.canonicalize()?;
    let source = o.source.canonicalize()?;
    let executable = env::current_exe()?.canonicalize()?;
    let dependencies = dependencies(o, &executable);
    let frozen = FrozenSource::new(
        &source,
        &source.join("tests/desktop/remote-client-rust/src/main.rs"),
        &dependencies,
    )?;
    let mut command = isolation(o, &source, &output, &executable)?;
    let result = command.envs(environment(&o.tool("launcher"))?).status();
    let code = result
        .as_ref()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1);
    frozen.finish(&output, code)?;
    ensure(result?.success(), "Isolated remote provider fixture failed")
}
pub fn dispatch() -> Result<()> {
    let log = File::create(env::var("LUMEN_REMOTE_TEST_LOG")?)?;
    fs::write(
        env::var("LUMEN_REMOTE_TEST_PID")?,
        std::process::id().to_string(),
    )?;
    let error = Command::new(env::var("LUMEN_REMOTE_TEST_CLIENT")?)
        .args(env::args_os().skip(1))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .exec();
    Err(error.into())
}
fn isolation(o: &Options, source: &Path, output: &Path, executable: &Path) -> Result<Command> {
    let mut command = Command::new(o.tool("isolation"));
    command.arg("run");
    command.args([
        "--source",
        source.to_str().ok_or("source")?,
        "--output",
        output.to_str().ok_or("output")?,
    ]);
    if o.effects {
        command.arg("--software-graphics");
    }
    if o.protocol == "ssh" {
        command.args(["--private-pty", "--ssh-fixture"]);
    }
    command.arg("--").arg(executable).args([
        "--inside",
        "--source",
        "/source",
        "--output",
        "/artifacts/result",
        "--protocol",
        &o.protocol,
        "--scenario",
        &o.scenario,
    ]);
    for (name, path) in &o.tools {
        command.arg(format!("--{name}")).arg(path);
    }
    if o.effects {
        command.arg("--effects");
    }
    Ok(command)
}
