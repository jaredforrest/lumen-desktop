use super::*;
pub(super) fn run(options: &Options) -> Result<()> {
    let private = options.private.as_ref().ok_or("Private runtime required")?;
    let out = &options.output;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    require(
        values
            .get("DBUS_SESSION_BUS_ADDRESS")
            .is_some_and(|address| address.starts_with("unix:")),
        "Private D-Bus address required",
    )?;
    let swaymsg = program("swaymsg", &values)?;
    let quickshell = program("quickshell", &values)?;
    let foot = program("foot", &values)?;
    let grim = program("grim", &values)?;
    let mut children = Children(Vec::new());
    compositor(options, out, private, &mut children, &mut values)?;
    let (cid, bid) = initial(out, &mut children, &foot, &values, &swaymsg)?;
    let rid = replacement(
        out,
        &mut children,
        Programs {
            foot: &foot,
            values: &values,
            swaymsg: &swaymsg,
        },
        cid,
    )?;
    let fixture = assets(options, out, private)?;
    children.launch(
        &options.keyboard,
        &["-s", "60000"],
        &values,
        &out.join("keyboard.log"),
    )?;
    children.launch(
        &quickshell,
        &["-p", fixture.to_str().ok_or("Fixture path invalid")?],
        &values,
        &out.join("picker.log"),
    )?;
    let picker = Picker {
        quickshell: &quickshell,
        fixture: &fixture,
        values: &values,
        swaymsg: &swaymsg,
    };
    picker.check(options, out, &grim, (cid, bid, rid))
}
fn compositor(
    options: &Options,
    out: &Path,
    private: &Path,
    children: &mut Children,
    values: &mut Environment,
) -> Result<()> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        "output * resolution 1200x800\nseat seat0 fallback true\n",
    )?;
    children.launch(
        &options.sway,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Sway config path invalid")?,
        ],
        values,
        &out.join("sway.log"),
    )?;
    let socket = wait("Sway socket", || first_file(private, "sway-ipc", ".lock"))?;
    values.insert("SWAYSOCK".into(), socket.display().to_string());
    let display = wait("Wayland display", || {
        first_file(private, "wayland-", ".lock")
    })?;
    values.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or("Wayland name missing")?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}
fn initial(
    out: &Path,
    children: &mut Children,
    foot: &Path,
    values: &Environment,
    swaymsg: &Path,
) -> Result<(i64, i64)> {
    for (name, log) in [
        ("overview-source", "source.log"),
        ("overview-bystander", "bystander.log"),
    ] {
        children.launch(
            foot,
            &[
                "-o",
                "resize-by-cells=no",
                &format!("--app-id={name}"),
                "sleep",
                "180",
            ],
            values,
            &out.join(log),
        )?;
    }
    let (source, bystander) = wait("source and bystander windows", || {
        let source = node_by_app(swaymsg, values, "overview-source")?;
        let bystander = node_by_app(swaymsg, values, "overview-bystander")?;
        Ok(source.zip(bystander))
    })?;
    let cid = id(&source)?;
    let bid = id(&bystander)?;
    Ok((cid, bid))
}
fn replacement(
    out: &Path,
    children: &mut Children,
    Programs {
        foot,
        values,
        swaymsg,
    }: Programs<'_>,
    cid: i64,
) -> Result<i64> {
    sway(
        swaymsg,
        values,
        &format!("[con_id={cid}] move container to workspace 2"),
    )?;
    children.launch(
        foot,
        &[
            "-o",
            "resize-by-cells=no",
            "--app-id=overview-replacement",
            "sleep",
            "180",
        ],
        values,
        &out.join("replacement.log"),
    )?;
    let rid = id(&wait("replacement window", || {
        node_by_app(swaymsg, values, "overview-replacement")
    })?)?;
    Ok(rid)
}
fn assets(options: &Options, out: &Path, private: &Path) -> Result<PathBuf> {
    copy_tree(&options.assets, &out.join("lumen-desktop"))?;
    let palette: Value = serde_json::from_slice(&fs::read(
        out.join("lumen-desktop/appearance/palette.json"),
    )?)?;
    let appearance = private.join("state/lumen-desktop/appearance.json");
    fs::create_dir_all(appearance.parent().ok_or("Appearance parent missing")?)?;
    fs::write(
        &appearance,
        json!({"palette":{
        "background":"#f2f2f4","surface":"#ffffff","field":"#e5e5e8","text":"#202023",
        "muted":"#6b6b70","border":"#c8c8ce","hover":"#dedee3","accent":"#007aff",
        "selectedText":"#ffffff"},"font":palette["font"],"preferences":{}})
        .to_string(),
    )?;
    let fixture = out.join("picker.qml");
    fs::write(&fixture, include_str!("../fixture.qml"))?;
    Ok(fixture)
}

struct Programs<'a> {
    foot: &'a Path,
    values: &'a Environment,
    swaymsg: &'a Path,
}
