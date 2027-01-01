//! Exercise the real Dock blur's allocation and layout across live policy changes.
use lumen_display_visual_fixtures::{Result, Session, copy_tree, ensure, s, wait};
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

fn main() -> Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    ensure(
        args.len() == 4,
        "Expected launcher, Sway, asset source and fresh output directory",
    )?;
    let [launcher, sway, source, output] = args.as_slice() else {
        unreachable!()
    };
    for mode in ["fallback", "compositor", "software"] {
        let mut session = Session::new(&output.join(mode), launcher, sway, "dock-blur")?;

        let fixture = instrument(&session, source)?;
        configure(&mut session, mode);
        launch(&mut session, sway, &fixture)?;
        let records = observe(&session, &fixture, mode)?;
        fs::write(
            session.out.join("results.json"),
            serde_json::to_vec_pretty(&json!(records))?,
        )?;
        println!("DOCK_BLUR_PASS {mode}");
    }
    Ok(())
}

fn instrument(session: &Session, source: &Path) -> Result<PathBuf> {
    let fixture = session.out.join("shell.qml");
    fs::write(&fixture, include_str!("../../dock-wallpaper-blur.qml"))?;
    copy_tree(source, &session.out.join("assets"))?;
    let dock = session.out.join("assets/shell/Dock.qml");
    let original = fs::read_to_string(&dock)?;
    ensure(
        original.matches("id: wallpaperBlur").count() == 1,
        "Missing production blur loader",
    )?;
    fs::set_permissions(&dock, fs::Permissions::from_mode(0o600))?;
    // Observe creation without adding a test API to the production component.
    fs::write(&dock, original.replace("id: wallpaperBlur", "id: wallpaperBlur; objectName: \"test-wallpaper-blur\"; \
        property int testLoaded: 0; onLoaded: testLoaded++"))?;
    Ok(fixture)
}
fn configure(session: &mut Session, mode: &str) {
    session.set_many(&[
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
        ("WLR_RENDERER", "gles2"),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("QT_QPA_PLATFORM", "wayland"),
        ("QT_QPA_PLATFORMTHEME", ""),
        ("QT_ACCESSIBILITY", "0"),
        ("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0"),
        ("NO_AT_BRIDGE", "1"),
        ("GTK_A11Y", "none"),
        ("QSG_RHI_BACKEND", "opengl"),
    ]);
    session.set(
        "QT_QUICK_BACKEND",
        if mode == "software" {
            "software"
        } else {
            "rhi"
        },
    );
    session.set(
        "LUMEN_COMPOSITOR_EFFECTS",
        if mode == "compositor" { "1" } else { "0" },
    );
    session.set("PIPEWIRE_REMOTE", "no-pipewire");
    session.set(
        "PULSE_SERVER",
        format!("unix:{}/no-audio", session.root.path().display()),
    );
}
fn launch(session: &mut Session, sway: &Path, fixture: &Path) -> Result<()> {
    session.start_bus()?;
    let config = session.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x720\nseat seat0 fallback true\n",
    )?;
    session.launch(
        &s(sway),
        &["--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    session.wait_sway(1)?;
    session.launch(
        "quickshell",
        &["--no-duplicate", "-p", &s(&fixture)],
        "shell.log",
        false,
    )?;
    Ok(())
}
fn status(session: &Session, fixture: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&session.call(
        "quickshell",
        &["-p", &s(&fixture), "ipc", "call", "blurAudit", "status"],
    )?)?)
}
fn observe(session: &Session, fixture: &Path, mode: &str) -> Result<Vec<Value>> {
    let initial = wait("initial Dock", 15, || {
        let value = status(session, fixture)?;
        Ok(
            (value["found"] == true && value["dockWidth"].as_f64().is_some_and(|n| n > 0.0))
                .then_some(value),
        )
    })?;
    if mode == "compositor" {
        ensure(
            initial["loaded"] == 0,
            "Hidden compositor blur was constructed at startup",
        )?;
    }
    let mut records = vec![initial];
    for (position, reduced, background, size) in [
        ("bottom", false, "#f2f2f4", 48),
        ("bottom", true, "#f2f2f4", 48),
        ("bottom", false, "#f2f2f4", 64),
        ("bottom", false, "#000000", 64),
        ("bottom", false, "#f2f2f4", 48),
        ("left", false, "#f2f2f4", 48),
        ("right", false, "#f2f2f4", 48),
        ("bottom", false, "#f2f2f4", 72),
    ] {
        session.call(
            "quickshell",
            &[
                "-p",
                &s(&fixture),
                "ipc",
                "call",
                "blurAudit",
                "configure",
                position,
                &reduced.to_string(),
                background,
                &size.to_string(),
            ],
        )?;
        let enabled = mode == "fallback" && position == "bottom" && !reduced && background != "#000000";
        let observed = layout(session, fixture, enabled)?;
        if enabled {
            ensure(
                observed["source"]
                    .as_str()
                    .is_some_and(|v| v.ends_with("/wallpaper.png")),
                "Wallpaper source changed",
            )?;
        }
        if mode == "compositor" {
            ensure(
                observed["loaded"] == 0,
                "Hidden compositor blur was constructed after a policy change",
            )?;
        }
        records.push(observed);
    }
    Ok(records)
}
fn layout(session: &Session, fixture: &Path, enabled: bool) -> Result<Value> {
    wait("live blur policy and layout", 10, || {
        let v = status(session, fixture)?;
        let valid = v["active"] == enabled
            && v["item"] == enabled
            && (!enabled
                || (v["imageReady"] == true
                    && v["width"] == v["dockWidth"]
                    && v["height"] == v["shelf"]));
        Ok(valid.then_some(v))
    })
}
