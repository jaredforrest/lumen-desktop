use super::*;

pub(super) fn seed(f: &mut Fixture) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let folder = f.desktop.join("Folder");
    fs::create_dir(&folder)?;
    let document = f.desktop.join("document.txt");
    fs::write(&document, "desktop original")?;
    let incoming = f.runtime.join("Incoming");
    fs::create_dir(&incoming)?;
    let collision = incoming.join("collision.txt");
    fs::write(&collision, "source collision")?;
    let fresh = incoming.join("fresh.txt");
    fs::write(&fresh, "source fresh")?;
    fs::write(folder.join("collision.txt"), "existing destination")?;
    Ok((folder, document, collision, fresh))
}

pub(super) fn launch(
    f: &mut Fixture,
    collision: &std::path::Path,
    fresh: &std::path::Path,
) -> Result<(PathBuf, PathBuf)> {
    let desktop = f.options.output.join("desktop.qml");
    let peer = f.options.output.join("peer.qml");
    fs::write(
        &desktop,
        include_str!("../../drag-desktop.qml").replace("@ASSETS@", &f.assets.display().to_string()),
    )?;
    fs::write(
        &peer,
        include_str!("../../drag-peer.qml")
            .replace("@COLLISION_URI@", &uri(collision))
            .replace("@FRESH_URI@", &uri(fresh)),
    )?;
    f.start(
        "output HEADLESS-1 resolution 1440x1000\nxwayland disable\nseat seat0 fallback true\n",
        "60000",
    )?;
    f.launch(
        "quickshell",
        &["-p", desktop.to_str().ok_or("Desktop QML path")?],
        "desktop",
        false,
    )?;
    wait_true("Desktop native rows", || {
        Ok(state(f, &desktop)?["count"] == 2)
    })?;
    f.launch(
        "quickshell",
        &["-p", peer.to_str().ok_or("Peer QML path")?],
        "peer",
        false,
    )?;
    wait_true("Native peer", || {
        Ok(state(f, &peer)?["received"] == json!([]))
    })?;
    Ok((desktop, peer))
}

pub(super) fn position(f: &mut Fixture) -> Result<()> {
    f.sway(&[
        "[title=\"NativeFilePeer\"]",
        "floating",
        "enable,",
        "resize",
        "set",
        "720",
        "960,",
        "move",
        "position",
        "0",
        "0",
    ])?;
    pause(300);
    f.sway(&[
        "-t",
        "send_tick",
        &json!({"kind":"lumen-drag","version":1,"seat":"seat0","active":true,"serial":999999})
            .to_string(),
    ])?;
    pause(200);
    Ok(())
}
