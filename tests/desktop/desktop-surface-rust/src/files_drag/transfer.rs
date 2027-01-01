use super::*;

pub(super) fn prepare(
    f: &mut Fixture,
    (qml, peer_path): (&Path, &Path),
    crate::files_drag::Transfer {
        payload,
        mime,
        action,
    }: crate::files_drag::Transfer<'_>,
    target: Option<&Path>,
) -> Result<u64> {
    f.ipc(qml, "filesDragTest", "clearError", &[])?;
    let previous = peer(f, peer_path)?["finished"]
        .as_u64()
        .ok_or("Peer finished count")?;
    peer_command(f, peer_path, "offer", &[payload, &action.to_string(), mime])?;
    if let Some(path) = target {
        wait_true("registered target after presentation cleanup", || {
            Ok(state(f, qml)?["targets"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["folder"] == path.display().to_string()
                        && row["visible"] == true
                        && row["enabled"] == true
                })
            }))
        })?;
    }
    Ok(previous)
}

pub(super) fn target_point(target: Option<&Path>, current: &Value) -> Result<(i64, i64)> {
    let (dx, dy) = if let Some(path) = target {
        let at = current["targets"]
            .as_array()
            .ok_or("Registered target geometry")?
            .iter()
            .find(|row| {
                row["folder"] == path.display().to_string()
                    && row["visible"] == true
                    && row["enabled"] == true
            })
            .ok_or("Visible registered target after cleanup")?;
        (
            at["x"].as_f64().ok_or("Target x")?.round() as i64,
            at["y"].as_f64().ok_or("Target y")?.round() as i64,
        )
    } else {
        (680, 650)
    };
    Ok((dx, dy))
}

pub(super) fn hover(
    f: &mut Fixture,
    (files_x, files_y): (i64, i64),
    (peer_x, peer_y): (i64, i64),
    (dx, dy): (i64, i64),
) -> Result<()> {
    let x = peer_x + 170;
    let y = peer_y + 110;
    f.cursor(x, y)?;
    for (command, delay) in [
        ("m 1 1".to_owned(), 100),
        ("p".to_owned(), 100),
        ("m 30 20".to_owned(), 150),
    ] {
        f.pointer(&format!("{command}\n"))?;
        pause(delay);
    }
    f.pointer(&format!(
        "m {} {}\n",
        files_x + dx - x - 31,
        files_y + dy - y - 21
    ))?;
    Ok(())
}

pub(super) fn release(
    f: &mut Fixture,
    (qml, peer_path): (&Path, &Path),
    cancel: bool,
    spring: Option<&Path>,
    previous: u64,
) -> Result<()> {
    if cancel {
        wait_true("actual accepted native Copy hover", || {
            Ok(state(f, qml)?["nativeDrop"]["containsDrag"] == true)
        })?;
        f.key("Escape")?;
    } else if let Some(destination) = spring {
        wait_true("actual spring folder navigation", || {
            let files = state(f, qml)?;
            let path = destination.display().to_string();
            Ok(files["path"] == path
                && files["ready"] == true
                && files["busy"] == false
                && files["nativeDrop"]["containsDrag"] == true
                && files["nativeDrop"]["destination"] == path)
        })?;
    } else {
        pause(200);
    }
    f.pointer("r\n")?;
    wait_true("incoming drag finished", || {
        Ok(peer(f, peer_path)?["finished"]
            .as_u64()
            .is_some_and(|count| count > previous))
    })?;
    Ok(())
}

pub(super) fn gesture(f: &mut Fixture, x: i64, y: i64, target_x: i64, target_y: i64) -> Result<()> {
    f.cursor(x, y)?;
    for (command, delay) in [
        ("m 1 1".to_owned(), 100),
        ("p".to_owned(), 100),
        ("m 30 20".to_owned(), 200),
        (
            format!("m {} {}", target_x - x - 31, target_y - y - 21),
            400,
        ),
        ("r".to_owned(), 150),
    ] {
        f.pointer(&format!("{command}\n"))?;
        pause(delay);
    }
    Ok(())
}

pub(crate) struct Transfer<'a> {
    pub payload: &'a str,
    pub mime: &'a str,
    pub action: u32,
}

#[derive(Default)]
pub(crate) struct DropPlan<'a> {
    pub target: Option<&'a Path>,
    pub cancel: bool,
    pub spring: Option<&'a Path>,
}
impl<'a> Transfer<'a> {
    pub fn copy(payload: &'a str, mime: &'a str) -> Self {
        Self {
            payload,
            mime,
            action: 1,
        }
    }
}
