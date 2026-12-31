use super::*;

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_keysym_from_name(name: *const std::ffi::c_char, flags: u32) -> u32;
}
pub(super) fn native_bindings(registry: &Value) -> Result<Vec<Value>> {
    registry["bindings"].as_array().ok_or("Native fixture registry missing")?
        .iter().filter(|row|row["enabled"]==true).map(|row|{
        let physical=&row["physical"];
        let key=std::ffi::CString::new(physical["key"].as_str().ok_or("Native key")?)?;
        let mut modifiers=0;
        for item in physical["modifiers"].as_array().ok_or("Native modifiers")?{
            modifiers|=match item.as_str(){Some("Shift")=>1,Some("Lock")=>2,Some("Control")=>4,Some("Mod1")=>8,
                Some("Mod2")=>16,Some("Mod3")=>32,Some("Mod4")=>64,Some("Mod5")=>128,
                _=>return Err("Unknown native modifier".into())};
        }
        Ok(json!({"kind":"symbol","keys":[unsafe{xkb_keysym_from_name(key.as_ptr(),1)}],"mode":row["mode"],
                    "device":physical["device"],"modifiers":modifiers,"group":null,
                    "release":physical["trigger"]=="release","locked":physical["locked"],
                    "inhibited":physical["inhibited"],"noRepeat":false}))
    }).collect()
}

pub(super) fn publish(bundle: &Value, config: &Path) -> Result<()> {
    let bundle = load(bundle.as_str().ok_or("Bundle path")?)?;
    fs::create_dir_all(config)?;
    for (field, name) in [
        ("registry", "shortcuts.json"),
        ("editor", "shortcut-editor.json"),
    ] {
        let next = config.join(format!(".{name}.next"));
        fs::write(
            &next,
            fs::read(bundle[field].as_str().ok_or("Generation path")?)?,
        )?;
        fs::rename(next, config.join(name))?;
    }
    Ok(())
}

pub(super) fn activate(
    bundle: &Value,
    root: &Path,
    manifest: &Value,
    values: &std::collections::BTreeMap<String, String>,
) -> Result<()> {
    let bundle = load(bundle.as_str().ok_or("Bundle")?)?;
    let source = bundle["registry"].as_str().ok_or("Registry")?;
    fs::write(root.join("live-generation"), source)?;
    let output = Command::new(manifest["witness"].as_str().ok_or("Witness")?)
        .arg(source)
        .env_clear()
        .envs(values)
        .output()?;
    require(
        output.status.success(),
        &format!(
            "Actual runtime witness failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

pub(super) fn invoke(
    helper: &str,
    request: &Value,
    values: &std::collections::BTreeMap<String, String>,
) -> Result<Value> {
    // timeout owns and reaps the helper; wait_with_output drains pipes while it
    // runs, so the observer cannot itself deadlock on a complete catalog reply.
    let mut child = Command::new("timeout")
        .args(["--kill-after=1s", "8s", helper])
        .env_clear()
        .envs(values)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    writeln!(child.stdin.take().ok_or("Input")?, "{request}")?;
    let out = child.wait_with_output()?;
    require(
        !matches!(out.status.code(), Some(124 | 137)),
        "Edit helper exceeded finite acceptance budget; killed and reaped",
    )?;
    let mut value: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Helper JSON: {e}; {}", String::from_utf8_lossy(&out.stderr)))?;
    value["exitSuccess"] = json!(out.status.success());
    Ok(value)
}
