use super::*;

pub(super) fn geometry(
    runtime: &Path,
    root: &Path,
    source: &std::path::Path,
    builder: &std::path::Path,
) -> Result<()> {
    let defaults = invoke(runtime, root, source, builder, &["sync"])?;
    require(
        defaults["windows"]["rememberOwnedGeometry"] == false,
        "Owned geometry default is not false",
    )?;
    let opted = invoke(
        runtime,
        root,
        source,
        builder,
        &["patch", "windows", r#"{"rememberOwnedGeometry":true}"#],
    )?;
    require(
        opted["windows"]["rememberOwnedGeometry"] == true,
        "Opt-in was not set",
    )?;
    let edited = invoke(
        runtime,
        root,
        source,
        builder,
        &["patch", "windows", r#"{"tileGap":12}"#],
    )?;
    require(
        edited["windows"]["rememberOwnedGeometry"] == true && edited["windows"]["tileGap"] == 12,
        "Unrelated window edit lost owned geometry opt-in",
    )?;
    for invalid in [
        json!({"rememberOwnedGeometry":1}),
        json!({"rememberOwnedGeometry":"true"}),
        json!({"rememberOwnedGeometry":null}),
    ] {
        reject(runtime, root, source, builder, &invalid.to_string())?;
    }
    Ok(())
}

pub(super) fn shortcuts(
    runtime: &Path,
    root: &Path,
    source: &std::path::Path,
    builder: &std::path::Path,
    empty: &Value,
    mapped: &Value,
) -> Result<()> {
    let changed = invoke(
        runtime,
        root,
        source,
        builder,
        &[
            "compare-set",
            "shortcuts",
            &empty.to_string(),
            &mapped.to_string(),
        ],
    )?;
    require(
        changed["shortcuts"] == *mapped,
        "Typed shortcut transaction failed",
    )?;
    reject_shortcut(
        runtime,
        root,
        source,
        builder,
        empty,
        &json!({"rebindings":{"window.fullscreen.toggle":null}}),
    )?;
    for invalid in [
        json!({"rebindings":{"window.fullscreen.toggle":true}}),
        json!({"rebindings":{"window.fullscreen.toggle":"--release Super_L"}}),
        json!({"rebindings":{"window.fullscreen.toggle":"Control+x exec invalid"}}),
    ] {
        reject_shortcut(runtime, root, source, builder, mapped, &invalid)?;
    }
    Ok(())
}

pub(super) fn restore(
    runtime: &Path,
    root: &Path,
    source: &std::path::Path,
    builder: &std::path::Path,
    current: &std::path::Path,
    mapped: &Value,
) -> Result<()> {
    require(current.is_symlink(), "Runtime bundle symlink missing")?;
    fs::remove_file(current)?;
    let restored = invoke(runtime, root, source, builder, &["sync"])?;
    require(
        restored["windows"]["rememberOwnedGeometry"] == true
            && restored["windows"]["tileGap"] == 12,
        "Authoritative settings did not survive runtime bundle loss",
    )?;
    require(current.is_symlink(), "Runtime bundle was not restored")?;
    require(
        restored["shortcuts"] == *mapped,
        "Shortcut preference did not survive runtime bundle loss",
    )?;
    Ok(())
}

pub(super) fn disable(
    runtime: &Path,
    root: &Path,
    source: &std::path::Path,
    builder: &std::path::Path,
    empty: &Value,
    mapped: &Value,
) -> Result<()> {
    let disabled = json!({"rebindings":{"window.fullscreen.toggle":null}});
    let value = invoke(
        runtime,
        root,
        source,
        builder,
        &[
            "compare-set",
            "shortcuts",
            &mapped.to_string(),
            &disabled.to_string(),
        ],
    )?;
    require(
        value["shortcuts"] == disabled,
        "Explicit shortcut disable was not durable",
    )?;
    let value = invoke(
        runtime,
        root,
        source,
        builder,
        &[
            "compare-set",
            "shortcuts",
            &disabled.to_string(),
            &empty.to_string(),
        ],
    )?;
    require(
        value["shortcuts"] == *empty && value["windows"]["tileGap"] == 12,
        "Restore lost unrelated settings",
    )?;
    Ok(())
}
