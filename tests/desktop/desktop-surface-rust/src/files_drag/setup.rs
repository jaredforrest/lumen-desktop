use super::*;

pub(super) fn seed(f: &mut Fixture) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let folder = f.runtime.join("Files");
    fs::create_dir(&folder)?;
    let source = folder.join("drag space # café.txt");
    let second = folder.join("second.txt");
    fs::write(&source, "original outbound bytes")?;
    fs::write(&second, "second outbound bytes")?;
    let incoming = f.runtime.join("Incoming");
    fs::create_dir(&incoming)?;
    Ok((folder, source, second, incoming))
}

pub(super) fn launch(
    f: &mut Fixture,
    folder: &std::path::Path,
    qml: &std::path::Path,
    gtk: bool,
    peer_qml: &std::path::Path,
) -> Result<()> {
    fs::write(
        qml,
        include_str!("../../files-drag.qml")
            .replace("@ASSETS@", "./assets")
            .replace(
                "@FOLDER@",
                &serde_json::to_string(&folder.display().to_string())?,
            ),
    )?;
    if !gtk {
        fs::write(peer_qml, include_str!("../../files-drag-peer.qml"))?;
    }
    f.start(
        "output HEADLESS-1 resolution 1600x1000\nxwayland disable\nseat seat0 fallback true\n",
        "60000",
    )?;
    f.launch(
        "quickshell",
        &["-p", qml.to_str().ok_or("Files QML path")?],
        "files",
        false,
    )?;
    wait_true("actual Files rows", || {
        Ok(state(f, qml)?["ready"] == true
            && state(f, qml)?["rows"]
                .as_array()
                .is_some_and(|r| r.len() == 2))
    })?;
    Ok(())
}

pub(super) fn launch_peer(f: &mut Fixture, gtk: bool, peer_qml: &std::path::Path) -> Result<()> {
    if gtk {
        let binary = std::env::current_exe()?
            .parent()
            .ok_or("Fixture binary parent")?
            .join("gtk-peer");
        let control = peer_qml.with_extension("control.json");
        f.launch(
            binary.to_str().ok_or("GTK peer binary")?,
            &[
                control.to_str().ok_or("GTK control path")?,
                peer_qml.to_str().ok_or("GTK receipt path")?,
            ],
            "peer",
            false,
        )?;
    } else {
        f.launch(
            "quickshell",
            &["-p", peer_qml.to_str().ok_or("Peer QML path")?],
            "peer",
            false,
        )?;
    }
    wait_true("independent Qt URI peer", || {
        Ok(peer(f, peer_qml)?["received"] == json!([]))
    })?;
    position(f, "Files — Files", "0", "760")?;
    position(f, "FilesDropPeer", "850", "650")?;
    Ok(())
}

fn position(f: &Fixture, title: &str, x: &str, width: &str) -> Result<()> {
    f.sway(&[
        &format!("[title=\"^{title}$\"]"),
        "floating",
        "enable,",
        "resize",
        "set",
        width,
        "900,",
        "move",
        "position",
        x,
        "0",
    ])?;
    Ok(())
}
