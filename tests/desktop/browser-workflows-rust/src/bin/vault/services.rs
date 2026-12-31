use super::*;

fn run_child(mut command: Command, log: &Path) -> Result<Child> {
    let logfile = File::create(log)?;
    command
        .stdout(Stdio::from(logfile.try_clone()?))
        .stderr(Stdio::from(logfile));
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    Ok(command.spawn()?)
}
fn bus(o: &Options, environment: &mut BTreeMap<String, String>) -> Result<Child> {
    let config = o.output.join("bus.conf");
    fs::write(
        &config,
        "<busconfig><type>session</type><listen>unix:tmpdir=/run/fixture</listen><policy context=\"default\"><allow \
            own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
    )?;
    let log = File::create(o.output.join("bus.log"))?;
    let mut command = Command::new(&o.bus);
    command.args([
        "--nofork",
        "--print-address=1",
        &format!("--config-file={}", config.display()),
    ]);
    command.stdout(Stdio::piped()).stderr(Stdio::from(log));
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().ok_or("Private bus stdout missing")?;
    let mut poll = libc::pollfd {
        fd: stdout.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    if unsafe { libc::poll(&mut poll, 1, 5000) } <= 0 {
        return Err(fail("Private bus startup timed out"));
    }
    let mut address = String::new();
    BufReader::new(stdout).read_line(&mut address)?;
    if !address.starts_with("unix:") {
        return Err(fail("Private bus address missing"));
    }
    environment.insert("DBUS_SESSION_BUS_ADDRESS".into(), address.trim().into());
    Ok(child)
}
pub(super) fn start(
    o: &Options,
    ca: &Path,
    processes: &mut Vec<Child>,
) -> Result<BTreeMap<String, String>> {
    let mut environment: BTreeMap<String, String> = env::vars().collect();
    environment.insert(
        "FONTCONFIG_FILE".into(),
        o.font_config.display().to_string(),
    );
    environment.insert("NODE_EXTRA_CA_CERTS".into(), ca.display().to_string());
    environment.insert("LUMEN_FIXTURE_PASSWORD".into(), String::new());
    environment.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        "unix:path=/run/fixture/no-system-bus".into(),
    );
    let path = format!(
        "{}:{}",
        o.bus.parent().ok_or("Bus parent missing")?.display(),
        environment.get("PATH").map(String::as_str).unwrap_or("")
    );
    environment.insert("PATH".into(), path);
    processes.push(bus(o, &mut environment)?);
    let data = Path::new("/home/fixture/vault");
    fs::create_dir(data)?;
    let mut server_env = environment.clone();
    for (key, value) in [
        ("DATA_FOLDER", data.display().to_string()),
        ("WEB_VAULT_FOLDER", o.web.display().to_string()),
        ("ROCKET_ADDRESS", "127.0.0.1".into()),
        ("ROCKET_PORT", "8238".into()),
        ("DOMAIN", ORIGIN.into()),
        ("SIGNUPS_ALLOWED", "true".into()),
        ("SIGNUPS_VERIFY", "false".into()),
        ("LOG_LEVEL", "error".into()),
        ("IP_HEADER", "none".into()),
    ] {
        server_env.insert(key.into(), value);
    }
    let mut server = Command::new(&o.server);
    server.env_clear().envs(&server_env);
    processes.push(run_child(server, &o.output.join("server.log"))?);
    Ok(environment)
}
pub(super) fn cleanup(
    processes: &mut Vec<Child>,
    browser: &mut Option<PipeTransport>,
    https: &mut Option<PrivateHttps>,
    guard: &ArtifactSecrets,
    output: &Path,
) -> Result<usize> {
    let mut errors = Vec::new();
    if let Some(browser) = browser.take() {
        if browser.close().is_err() {
            errors.push("browser");
        }
    }
    if let Some(https) = https.as_mut() {
        if https.close().is_err() {
            errors.push("https");
        }
    }
    for child in processes.iter_mut().rev() {
        if child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGTERM);
            }
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if child.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGKILL);
            }
        }
        if child.wait().is_err() {
            errors.push("child");
        }
    }
    let audited = match guard.audit(output) {
        Ok(files) => files,
        Err(_) => {
            errors.push("artifact-audit");
            0
        }
    };
    if !errors.is_empty() {
        return Err(fail(format!(
            "Disposable fixture cleanup failed: {}",
            errors.join(",")
        )));
    }
    Ok(audited)
}
