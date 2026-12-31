use super::*;

pub(super) fn show_greeter(
    out: &Path,
    assets: &std::path::Path,
    f: &mut Fixture,
) -> Result<(PathBuf, usize)> {
    let greeterfile = assets.join("auth/greeter.qml");
    let original = fs::read_to_string(&greeterfile)?;
    let end = original.rfind('}').ok_or("Greeter root not found")?;
    fs::write(
        &greeterfile,
        format!(
            "{}IpcHandler {{target:\"fixture\";function passwordMasked():bool{{return !root.echoResponse && \
                !root.responseReady;}}}}{}",
            &original[..end],
            &original[end..]
        ),
    )?;
    let greeter = f.launch(&["quickshell", "-p", &path(&greeterfile)], "greeter")?;
    thread::sleep(Duration::from_secs(2));
    require(
        f.children[greeter].try_wait()?.is_none(),
        fs::read_to_string(out.join("greeter.log"))?,
    )?;
    f.screenshot("login.png")?;
    Ok((greeterfile, greeter))
}

pub(super) fn rejected(
    f: &mut Fixture,
    requests: &Arc<Mutex<Vec<Value>>>,
    greeterfile: &std::path::Path,
) -> Result<Vec<&'static str>> {
    f.call(&[
        "wtype",
        "-s",
        "300",
        "wrong-password",
        "-k",
        "Return",
        "-s",
        "100",
    ])?;
    wait("rejected greetd request", || {
        Ok((requests.lock().unwrap().len() >= 2).then_some(()))
    })?;
    thread::sleep(Duration::from_millis(500));
    require(
        !requests
            .lock()
            .unwrap()
            .iter()
            .any(|v| v["type"] == "start_session"),
        "Wrong password started a session",
    )?;
    let masked = f.ipc(greeterfile, "fixture", "passwordMasked")?;
    require(
        masked == "true",
        format!("Password masking not reset: {masked:?}"),
    )?;
    let checks = vec![
        "visible challenge failure resets password masking",
        "incorrect greetd response rejected",
    ];
    Ok(checks)
}

pub(super) fn accepted(
    f: &mut Fixture,
    requests: &Arc<Mutex<Vec<Value>>>,
    greeter: usize,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    f.screenshot("login-error.png")?;
    f.call(&[
        "wtype",
        "-s",
        "300",
        "fixture-password",
        "-k",
        "Return",
        "-s",
        "100",
    ])?;
    wait("session launch", || {
        Ok(requests
            .lock()
            .unwrap()
            .iter()
            .any(|v| v["type"] == "start_session")
            .then_some(()))
    })?;
    wait("greeter exit", || {
        Ok(f.children[greeter].try_wait()?.map(|_| ()))
    })?;
    let start_commands: Vec<Value> = requests
        .lock()
        .unwrap()
        .iter()
        .filter(|v| v["type"] == "start_session")
        .map(|v| v["cmd"].clone())
        .collect();
    require(
        start_commands == [json!(["/bin/true"])],
        format!("Unexpected session command: {start_commands:?}"),
    )?;
    checks.push("correct greetd response launches configured session");
    Ok(())
}

pub(super) fn timing(options: &Options, out: &Path, checks: &mut Vec<&'static str>) -> Result<()> {
    let greeter_log = fs::read_to_string(out.join("greeter.log"))?;
    let phases: Vec<&str> = greeter_log
        .lines()
        .filter_map(|line| line.split_once("lumen-auth-startup phase="))
        .filter_map(|(_, phase)| phase.split_whitespace().next())
        .collect();
    let expected = if options.startup_timing {
        vec![
            "focused-frame",
            "submitted",
            "challenge",
            "denied",
            "focused-frame",
            "submitted",
            "challenge",
            "authenticated",
        ]
    } else {
        vec![]
    };
    require(
        phases == expected,
        format!("Unexpected authentication timing labels: {phases:?}"),
    )?;
    checks.push("authentication timing is opt-in, ordered, and contains only fixed labels");
    Ok(())
}
