use super::*;
pub fn installed_environment(
    options: &Options,
) -> Result<std::collections::BTreeMap<String, String>> {
    let mut values = private_environment()?;
    let installed = launcher_environment(&options.launcher)?;
    for key in [
        "PATH",
        "QML_IMPORT_PATH",
        "QT_PLUGIN_PATH",
        "LUMEN_DESKTOP_ASSETS",
    ] {
        if let Some(v) = installed.get(key) {
            values.insert(key.into(), v.clone());
        }
    }
    values.insert(
        "FONTCONFIG_FILE".into(),
        options.fontconfig.display().to_string(),
    );
    Ok(values)
}

pub fn acceptance(label: &str, run: fn(&Options) -> Result<()>) {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.run {
            run(&options)
        } else if options.inside {
            inner_with_timeout(&options, 60)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("FAIL {label}: {error}");
        std::process::exit(1);
    }
}

pub fn run_qml(
    values: &BTreeMap<String, String>,
    case: &Path,
    qml: &Path,
) -> Result<(std::process::ExitStatus, String)> {
    let output = Command::new("timeout")
        .args(["20s", "quickshell", "-p"])
        .arg(qml)
        .env_clear()
        .envs(values)
        .output()?;
    let log = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    fs::write(case.join("qml.log"), &log)?;
    Ok((output.status, log))
}
