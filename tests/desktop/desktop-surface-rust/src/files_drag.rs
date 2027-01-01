use crate::harness::{Fixture, Options, Result, pause, require, save, wait_true};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};
pub(super) fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(*byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}
pub(super) fn state(f: &Fixture, qml: &Path) -> Result<Value> {
    f.state(qml, "filesDragTest")
}
fn peer(f: &Fixture, qml: &Path) -> Result<Value> {
    if qml.extension().is_some_and(|ext| ext == "json") {
        Ok(serde_json::from_slice(&fs::read(qml)?)?)
    } else {
        f.state(qml, "filesPeerTest")
    }
}
fn peer_command(f: &Fixture, path: &Path, method: &str, args: &[&str]) -> Result<()> {
    if !path.extension().is_some_and(|ext| ext == "json") {
        f.ipc(path, "filesPeerTest", method, args)?;
        return Ok(());
    }
    let control = path.with_extension("control.json");
    let mut value: Value = fs::read(&control)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(json!({"generation":0,"clear":0,"actions":1,"uri":""}));
    let generation = value["generation"]
        .as_u64()
        .ok_or("GTK control generation")?
        + 1;
    value["generation"] = json!(generation);
    match method {
        "clear" => value["clear"] = json!(generation),
        "offer" => {
            value["uri"] = json!(args[0]);
            value["actions"] = json!(args[1].parse::<u64>()?);
            value["mime"] = json!(args[2]);
        }
        _ => return Err("Unknown GTK peer command".into()),
    }
    let temporary = control.with_extension("pending");
    fs::write(&temporary, serde_json::to_vec(&value)?)?;
    fs::rename(temporary, &control)?;
    wait_true("GTK control consumed", || {
        Ok(peer(f, path)?["configGeneration"] == generation)
    })
}
pub(crate) use transfer::{DropPlan, Transfer};
pub(super) fn offer(
    f: &mut Fixture,
    (qml, peer_path): (&Path, &Path),
    label: &str,
    data: Transfer<'_>,
    DropPlan {
        target,
        cancel,
        spring,
    }: DropPlan<'_>,
) -> Result<Value> {
    let Transfer {
        action,
        mime,
        payload,
    } = data;
    let previous = transfer::prepare(f, (qml, peer_path), data, target)?;
    let current = state(f, qml)?;
    let title = current["title"].as_str().ok_or("Owned Files title")?;
    let (files_x, files_y) = origin(f, title)?;
    let (peer_x, peer_y) = origin(f, "FilesDropPeer")?;
    let (dx, dy) = transfer::target_point(target, &current)?;
    save(
        &f.options
            .output
            .join(format!("incoming-{label}-prepared.json")),
        &json!({"files":current,"target_folder":target,"target_point":{"x":dx,"y":dy}}),
    )?;
    transfer::hover(f, (files_x, files_y), (peer_x, peer_y), (dx, dy))?;
    transfer::release(f, (qml, peer_path), cancel, spring, previous)?;
    let receipt = json!({"case":label,"requested_action":action,"mime":mime,"payload":payload,"peer":peer(f,peer_path)?,
            "files":state(f,qml)?});
    save(
        &f.options.output.join(format!("incoming-{label}.json")),
        &receipt,
    )?;
    Ok(receipt)
}
use transfer::gesture;
pub(super) fn origin(f: &Fixture, title: &str) -> Result<(i64, i64)> {
    fn find<'a>(value: &'a Value, title: &str) -> Option<&'a Value> {
        if value["name"] == title && value["pid"].is_number() {
            return Some(value);
        }
        for key in ["nodes", "floating_nodes"] {
            for child in value[key].as_array().into_iter().flatten() {
                if let Some(found) = find(child, title) {
                    return Some(found);
                }
            }
        }
        None
    }
    let tree: Value = serde_json::from_str(&f.sway(&["-t", "get_tree"])?)?;
    let node = find(&tree, title).ok_or("Owned native window absent")?;
    let coordinate = |key: &str| -> Result<i64> {
        Ok(node["rect"][key].as_i64().ok_or("Native outer geometry")?
            + node["window_rect"][key]
                .as_i64()
                .ok_or("Native surface geometry")?)
    };
    Ok((coordinate("x")?, coordinate("y")?))
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (folder, source, second, incoming) = setup::seed(&mut f)?;
    let qml = f.options.output.join("files.qml");
    std::os::unix::fs::symlink(&f.assets, f.options.output.join("assets"))?;
    let gtk = f.options.scenario == "files-drag-gtk";
    let peer_qml = f
        .options
        .output
        .join(if gtk { "peer.json" } else { "peer.qml" });
    setup::launch(&mut f, &folder, &qml, gtk, &peer_qml)?;
    setup::launch_peer(&mut f, gtk, &peer_qml)?;
    if f.options.scenario == "files-drag-copy-undo" {
        return crate::files_copy_undo::run(&mut f, &qml, &peer_qml, &folder, &incoming);
    }
    let expected = vec![file_uri(&source), file_uri(&second)];
    let mut ledger = Ledger::default();
    outgoing::outbound(
        &mut f,
        (&source, &second),
        (&qml, &peer_qml),
        &expected,
        &mut ledger,
    )?;
    incoming::actions(
        &mut f,
        (&folder, &incoming),
        (&qml, &peer_qml),
        gtk,
        &mut ledger,
    )?;
    incoming::cancel(&mut f, &folder, &incoming, (&qml, &peer_qml), &mut ledger)?;
    incoming::invalid(&mut f, &folder, &incoming, (&qml, &peer_qml), &mut ledger)?;
    folder_drops(&mut f, &folder, &incoming, (&qml, &peer_qml), &mut ledger)?;
    report::job_history(&mut f, &folder, &qml, gtk, &ledger)?;
    report::retained(&mut f, gtk, &peer_qml, &ledger)?;
    report::write(&mut f, &qml, &ledger)
}
mod destination;
mod incoming;
mod outgoing;
mod setup;
mod transfer;

fn folder_drops(
    f: &mut Fixture,
    folder: &std::path::Path,
    incoming: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    ledger: &mut Ledger,
) -> Result<()> {
    destination::conflict(f, folder, incoming, (qml, peer_qml), ledger)?;

    let destination = destination::create(f, folder, qml)?;

    destination::drop_into_folder(f, (folder, incoming), (qml, peer_qml), ledger, &destination)?;

    Ok(())
}

#[derive(Default)]
struct Ledger {
    results: Vec<Value>,
    source_snapshots: Vec<(PathBuf, String)>,
    expected_jobs: usize,
}
mod report;
