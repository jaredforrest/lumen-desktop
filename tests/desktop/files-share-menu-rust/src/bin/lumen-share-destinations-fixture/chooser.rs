use super::*;

pub(super) fn prepare(
    values: &mut std::collections::BTreeMap<String, String>,
    out: &Path,
    intent: &Value,
    palette: &Value,
    mode: &str,
    width: i32,
    scale: f64,
) -> Result<(PathBuf, PathBuf)> {
    let name = format!("{mode}-{width}-{scale}");
    let case = out.join(&name);
    fs::create_dir(&case)?;
    let appearance = case.join("appearance.json");
    fs::write(
        &appearance,
        json!({"font":palette["font"],"palette":palette[mode],"preferences":{"textScale":scale}})
            .to_string(),
    )?;
    values.insert(
        "LUMEN_APPEARANCE_STATE".into(),
        appearance.display().to_string(),
    );
    values.insert(
        "SHARE_FIXTURE_REQUEST_LOG".into(),
        case.join("requests.json").display().to_string(),
    );
    let qml = out.join(format!("{name}.qml"));
    let source = include_str!("../../../share_fixture.qml")
        .replace("FIXTURE_INTENT", &intent.to_string())
        .replace("FIXTURE_WIDTH", &width.to_string())
        .replace("FIXTURE_SCALE", &scale.to_string())
        .replace(
            "FIXTURE_DARK",
            if mode == "dark" { "true" } else { "false" },
        )
        .replace("FIXTURE_IMAGE", case.join("chooser.png").to_str().unwrap());
    fs::write(&qml, source)?;
    Ok((case, qml))
}

pub(super) fn run_case(
    values: &std::collections::BTreeMap<String, String>,
    case: &std::path::Path,
    qml: PathBuf,
) -> Result<Value> {
    let output = Command::new("timeout")
        .args(["20s", "quickshell", "-p"])
        .arg(&qml)
        .env_clear()
        .envs(values)
        .output()?;
    let log = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    fs::write(case.join("qml.log"), &log)?;
    require(
        output.status.success(),
        &format!("Share chooser failed {log}"),
    )?;
    require(
        ![
            "warn",
            "typeerror",
            "referenceerror",
            "binding loop",
            "share_destinations_fail",
        ]
        .iter()
        .any(|m| log.to_lowercase().contains(m)),
        &format!("Unexpected chooser diagnostic {log}"),
    )?;
    let result: Value = serde_json::from_str(
        log.lines()
            .find_map(|line| line.split_once("SHARE_DESTINATIONS_PASS ").map(|(_, r)| r))
            .ok_or("No chooser success record")?,
    )?;
    Ok(result)
}

pub(super) fn verify_requests(
    original: &std::path::Path,
    intent: &Value,
    case: &std::path::Path,
) -> Result<()> {
    let requests: Vec<Value> = serde_json::from_slice(&fs::read(case.join("requests.json"))?)?;
    require(requests.len() == 4, "Exactly four explicit requests")?;
    require(
        requests.iter().all(|r| r["files"] == intent["selection"]),
        "Captured file identity unchanged",
    )?;
    require(
        fs::read(original)? == b"Original synthetic bytes",
        "Original changed",
    )?;
    require(
        fs::metadata(case.join("chooser.png"))?.len() > 1000,
        "Software capture absent",
    )?;
    Ok(())
}

pub(super) fn verify_paint(case: &std::path::Path) -> Result<()> {
    let frame = image::open(case.join("chooser.png"))?.to_rgb8();
    let colors = frame
        .pixels()
        .map(|pixel| pixel.0)
        .collect::<std::collections::HashSet<_>>();
    require(
        colors.len() > 32,
        "Software frame must contain painted chooser content",
    )?;
    Ok(())
}
