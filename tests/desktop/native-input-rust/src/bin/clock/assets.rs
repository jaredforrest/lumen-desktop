use super::*;

pub(super) fn copy(out: &std::path::Path, f: &mut Session) -> Result<(PathBuf, PathBuf)> {
    let installed = PathBuf::from(
        f.env
            .get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Installed desktop assets missing")?,
    );
    let assets = out.join("assets");
    copy_tree(&installed, &assets)?;
    let source = assets.join("shell");
    for name in [
        "MenuBar.qml",
        "NotificationPanel.qml",
        "CalendarCard.qml",
        "CalendarCardContent.qml",
        "shell.qml",
    ] {
        ensure(
            fs::read(source.join(name))?
                == fs::read(Path::new("/source/res/lumen-desktop/shell").join(name))?,
            format!("Installed clock source mismatch: {name}"),
        )?
    }
    Ok((assets, source))
}

pub(super) fn probe(out: &std::path::Path, source: &std::path::Path) -> Result<()> {
    let probe = r#"
 function clockProbe(){
  function hover(item){
    if(item.containsMouse!==undefined && item.containsMouse)return true;
    return (item.children || []).some(child=>hover(child));
  }
  const point=clockButton.mapToItem(bar.contentItem,0,0);
  return {menu:menu,clock:{x:point.x,y:point.y,w:clockButton.width,h:clockButton.height,
    hovered:hover(clockButton)},
    layout:popupLayout(),popupFocused:popupContents.activeFocus};
 }
"#;
    patch(
        &source.join("MenuBar.qml"),
        ("id: bar", &format!("id: bar{probe}")),
        &out.join("menu-probe-manifest.json"),
        "Read-only clockProbe geometry/hover introspection after id:bar",
        1,
    )?;
    Ok(())
}

pub(super) fn append_observer(out: &std::path::Path, source: &std::path::Path) -> Result<()> {
    let target = source.join("shell.qml");
    let original = fs::read_to_string(&target)?;
    let (head, tail) = original
        .rsplit_once('}')
        .ok_or("shell root brace missing")?;
    let addition = r#"
 IpcHandler {target:"clockAudit"
  function state():string{
    const bar=root.bars["HEADLESS-1"];
    return JSON.stringify({ready:!!bar,
        history:root.notifications.history.map(row=>({id:row.id,summary:row.summary,body:row.body})),
        bar:bar?bar.clockProbe():null});
  }
 }
"#;
    let modified = format!("{head}{addition}}}{tail}");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
    fs::write(&target, &modified)?;
    fs::write(
        out.join("shell-probe-manifest.json"),
        serde_json::to_vec_pretty(
            &json!({"originalSha256":sha_bytes(original.as_bytes()),"modifiedSha256":sha_bytes(modified.as_bytes()),
                    "transformation":"Append read-only clock/history status observer",
                    "roundtrip":format!("{head}}}{tail}")==original}),
        )?,
    )?;
    Ok(())
}

pub(super) fn calendar(out: &std::path::Path, source: &std::path::Path) -> Result<()> {
    let provider = out.join("calendar-provider");
    symlink(env::current_exe()?, &provider)?;
    patch(
        &source.join("CalendarCard.qml"),
        (
            "[\"lumen-calendar\"]",
            &serde_json::to_string(&vec![s(&provider)])?,
        ),
        &out.join("calendar-provider-manifest.json"),
        "Fixed local synthetic calendar command only",
        2,
    )?;
    Ok(())
}

pub(super) fn settings(f: &mut Session, assets: &std::path::Path) -> Result<()> {
    let state = f.root.path().join("history");
    f.set("LUMEN_NOTIFICATION_STATE", s(&state));
    let settings = f.root.path().join("settings.json");
    fs::write(
        &settings,
        serde_json::to_vec(&json!({"notifications":{"preview":"when_unlocked","policies":{}}}))?,
    )?;
    f.set("LUMEN_NIX_SETTINGS_ACTIVE", s(&settings));
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let appearance = PathBuf::from(f.env.get("XDG_STATE_HOME").ok_or("State home")?)
        .join("lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent")?)?;
    fs::write(
        &appearance,
        serde_json::to_vec(
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{"reduceMotion":true}}),
        )?,
    )?;
    Ok(())
}
