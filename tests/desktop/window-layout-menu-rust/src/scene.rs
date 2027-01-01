use super::*;

pub(super) fn run(
    options: &Options,
    output: &std::path::Path,
    values: &BTreeMap<String, String>,
) -> Result<std::process::Output> {
    let assets = fs::canonicalize(env::current_dir()?.join("res/lumen-desktop/shell"))?;
    let scene_source = env::current_exe()?
        .parent()
        .ok_or("Executable directory missing")?
        .parent()
        .ok_or("Package root missing")?
        .join(if options.corner_preview {
            "share/lumen-window-layout-menu-fixture/corner-preview.qml"
        } else {
            "share/lumen-window-layout-menu-fixture/fixture.qml"
        });
    let scene = fs::read_to_string(scene_source)?
        .replace("@SHELL_ASSETS@", &format!("file:{}", assets.display()))
        .replace(
            "@CORNER_CAPTURE@",
            output
                .join("wide-corners.png")
                .to_str()
                .ok_or("Invalid capture path")?,
        );
    let scene_file = output.join("shell.qml");
    fs::write(&scene_file, scene)?;
    let result = Command::new(program("timeout", values)?)
        .arg("20s")
        .arg(program("quickshell", values)?)
        .arg("-p")
        .arg(&scene_file)
        .env_clear()
        .envs(values)
        .output()?;
    fs::write(output.join("quickshell.stdout.log"), &result.stdout)?;
    fs::write(output.join("quickshell.stderr.log"), &result.stderr)?;
    Ok(result)
}

pub(super) fn report(
    options: &Options,
    output: &std::path::Path,
    result: &std::process::Output,
) -> Result<()> {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    require(
        result.status.success(),
        format!("Layout menu scene exited {}: {text}", result.status),
    )?;
    require(
        text.contains(if options.corner_preview {
            "CORNER_PREVIEW_PASS"
        } else {
            "LAYOUT_MENU_PASS"
        }),
        format!("Layout menu did not complete checks: {text}"),
    )?;
    require(
        !text.contains("Failed to load"),
        format!("Layout menu load failed: {text}"),
    )?;
    let mut report = File::create(output.join("result.json"))?;
    report.write_all(if options.corner_preview {
        b"{\"passed\":true,\"checks\":[\"Wide native-frame visual capture produced; image review required\"]}\n"
    } else {
        b"{\"passed\":true,\"checks\":[\"Packaged layout menu validates targets, capabilities, popup ownership, \
        and visible opening on a private Qt compositor\"]}\n"
    })?;
    Ok(())
}
