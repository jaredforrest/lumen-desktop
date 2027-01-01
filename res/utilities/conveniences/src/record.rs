use super::{
    Command, Duration, Options, Path, PathBuf, Result, UNIT, choose, display, env,
    fs, menu, notify, region, run, unique_file,
};

fn recording_active() -> bool {
    Command::new("systemctl")
        .args(["--user", "show", UNIT, "-p", "ActiveState", "--value"])
        .output()
        .ok()
        .is_some_and(|result| {
            ["active", "activating", "deactivating"]
                .contains(&String::from_utf8_lossy(&result.stdout).trim())
        })
}
fn start_service(saved: PathBuf, recorder: Vec<String>) -> Result<()> {
    let wrapper = match env::var("LUMEN_UTILITIES_WRAPPER") {
        Ok(wrapper) => wrapper,
        Err(_) => env::current_exe()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned(),
    };
    let mut command = Command::new("systemd-run");
    command.args([
        "--user",
        "--collect",
        "--unit",
        UNIT,
        "--property=KillSignal=SIGINT",
        "--property=KillMode=mixed",
        "--property=TimeoutStopSec=30",
    ]);
    for key in [
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        if let Ok(value) = env::var(key) {
            command.args(["--setenv", &format!("{key}={value}")]);
        }
    }
    let status = command
        .arg(wrapper)
        .arg("record-worker")
        .arg(saved)
        .args(recorder)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Recording service was not started".into());
    }
    Ok(())
}
fn handle_existing(stop: bool) -> Result<bool> {
    if stop {
        if recording_active() {
            run("systemctl", &["--user", "stop", UNIT])?;
        }
        return Ok(true);
    }
    if recording_active() {
        if menu(
            "Recording in progress",
            &["Stop recording", "Keep recording"],
        )?
        .as_deref()
            == Some("Stop recording")
        {
            run("systemctl", &["--user", "stop", UNIT])?;
        }
        return Ok(true);
    }
    Ok(false)
}
pub(super) fn record(options: Options) -> Result<()> {
    if handle_existing(options.stop)? {
        return Ok(());
    }
    let Some(mode) = choose(
        options.mode.as_ref(),
        "Record screen",
        &["Region", "Display"],
    )?
    else {
        return Ok(());
    };
    let mut recorder = Vec::new();
    if mode == "Region" {
        let area = if options.geometry.is_some() {
            options.geometry
        } else {
            region()?
        };
        let Some(area) = area else {
            return Ok(());
        };
        recorder.extend(["-g".to_owned(), area]);
    } else {
        let output = if options.output.is_some() {
            options.output
        } else {
            display()?
        };
        let Some(output) = output else {
            return Ok(());
        };
        recorder.extend(["-o".to_owned(), output]);
    }
    let Some(audio) = choose(
        options.audio.as_ref(),
        "Audio",
        &["No audio", "Default audio source"],
    )?
    else {
        return Ok(());
    };
    if audio == "Default audio source" {
        recorder.push("--audio".into());
    }
    let destination = options.directory.unwrap_or_else(|| {
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("data/recordings")
    });
    let saved = unique_file(&destination, ".mp4")?;
    fs::remove_file(&saved).map_err(|e| e.to_string())?;
    start_service(saved, recorder)
}
pub(super) fn worker(file: &str, options: &[String]) -> Result<()> {
    let mut signals = signal_hook::iterator::Signals::new([libc::SIGINT, libc::SIGTERM])
        .map_err(|e| e.to_string())?;
    let mut child = Command::new("wf-recorder")
        .arg("-f")
        .arg(file)
        .args(options)
        .spawn()
        .map_err(|e| e.to_string())?;
    let pid = child.id() as i32;
    let started = std::time::Instant::now();
    let mut announced = false;
    let mut notice = None;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if signals.pending().next().is_some() {
            // SAFETY: only this loop reaps the recorder and try_wait confirmed it remains unreaped.
            unsafe { libc::kill(pid, libc::SIGINT) };
        }
        if !announced && started.elapsed() >= Duration::from_millis(500) {
            announced = true;
            notice = notify(
                "Screen recording is active",
                "Super+Shift+R opens the stop control.",
                None,
                true,
                None,
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let path = Path::new(file);
    if status.success() && fs::metadata(path).is_ok_and(|meta| meta.len() > 0) {
        notify(
            "Screen recording stopped",
            file,
            None,
            false,
            notice.as_deref(),
        );
        return Ok(());
    }
    notify(
        "Screen recording failed",
        "Check the lumen-screen-record user service log.",
        None,
        false,
        notice.as_deref(),
    );
    Err(format!("Screen recording failed: {status}"))
}
