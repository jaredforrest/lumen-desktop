#[path = "../../file_transfer_portal.rs"]
mod portal;
use super::*;

fn ipc(ctx: &Context, qml: &Path, target: &str, method: &str, args: &[&str]) -> Result<String> {
    let qml = path(qml);
    let mut command = vec!["-p", qml.as_str(), "ipc", "call", target, method];
    command.extend_from_slice(args);
    ctx.call("quickshell", &command)
}
fn state(ctx: &Context, qml: &Path, target: &str) -> Result<Value> {
    Ok(serde_json::from_str(&ipc(
        ctx,
        qml,
        target,
        "status",
        &[],
    )?)?)
}
fn records(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(fs::read_to_string(path)?
        .lines()
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()?)
}
fn uri(path: &Path) -> Result<String> {
    let mut result = String::from("file://");
    for byte in path.to_str().ok_or("Non-UTF8 offer path")?.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'.' | b'_' | b'~') {
            result.push(byte as char)
        } else {
            result.push_str(&format!("%{byte:02X}"))
        }
    }
    Ok(result)
}
fn installed(ctx: &Context, name: &str) -> Result<PathBuf> {
    for directory in ctx.vars.get("PATH").ok_or("No PATH")?.split(':') {
        let path = Path::new(directory).join(name);
        if path.is_file() {
            return Ok(path.canonicalize()?);
        }
    }
    Err(fail(format!("Missing installed {name}")))
}
fn instrument(ctx: &Context) -> Result<()> {
    let path = ctx.root.0.join("assets/shell/Dock.qml");
    let original = fs::read_to_string(&path)?;
    let alias = r#"
    property alias fixtureDropWorker:dropWorker
    property string fixtureResult:""
    property var fixtureEvents:[]
    function fixtureRecord(kind,key,event) {
        const offered = event.urls;
        fixtureEvents = fixtureEvents.concat([{kind:kind, key:key, hasUrls:event.hasUrls, length:offered.length,
            urls:Array.from(offered).map(url=>url.toString()), mapped:offered.map(url=>url.toString()),
            supportedActions:event.supportedActions}]);
    }
    function fixtureDrops() {
        const result = [];
        function visit(item) {
            if (item.itemData && item.index !== undefined) {
                const area = item.children.find(child => child.containsDrag !== undefined);
                if (area) result.push({key:item.itemData.key, contains:area.containsDrag});
            }
            for (const child of item.children || []) visit(child);
        }
        visit(surface);
        return result;
    }
"#;
    let result = "dock.fixtureResult=text;";
    let entered = "dock.fixtureRecord(\"enter\",tile.itemData.key,drag);";
    let dropped = "dock.fixtureRecord(\"drop\",tile.itemData.key,drop);";
    for needle in ["    id: dock", "onEntered:drag=>{", "onDropped:drop=>{"] {
        need(
            original.matches(needle).count() == 1,
            format!("Dock instrumentation anchor changed: {needle}"),
        )?;
    }
    let modified = original
        .replace("    id: dock", &format!("    id: dock{alias}"))
        .replace(
            "onStreamFinished:{try{const result=JSON.parse(text);",
            &format!("onStreamFinished:{{{result}try{{const result=JSON.parse(text);"),
        )
        .replace("onEntered:drag=>{", &format!("onEntered:drag=>{{{entered}"))
        .replace("onDropped:drop=>{", &format!("onDropped:drop=>{{{dropped}"));
    need(
        modified
            .replace(alias, "")
            .replace(result, "")
            .replace(entered, "")
            .replace(dropped, "")
            == original,
        "Dock instrumentation is not reversible",
    )?;
    fs::write(&path, &modified)?;
    save(
        &ctx.opt.output.join("instrumentation.json"),
        &json!({"originalSha256":format!("{:x}",Sha256::digest(original.as_bytes())),
        "modifiedSha256":format!("{:x}",Sha256::digest(modified.as_bytes())),"roundtrip":true}),
    )?;
    Ok(())
}
mod busy;
mod dispatch;
mod drag;
mod setup;
use drag::start_offer;
struct Offer {
    dock: PathBuf,
    peer: PathBuf,
    id: Value,
    opened: PathBuf,
    docs: PathBuf,
    alpha: PathBuf,
    beta: PathBuf,
    image: PathBuf,
    gate: PathBuf,
    gate_record: PathBuf,
    uris: Vec<String>,
    originals: [(PathBuf, String); 3],
}
fn target(ctx: &Context, qml: &Path, key: &str) -> Result<(f64, f64)> {
    let row = state(ctx, qml, "dockOffer")?;
    let index = row["keys"]
        .as_array()
        .ok_or("No Dock keys")?
        .iter()
        .position(|item| item == key)
        .ok_or("Target Dock key absent")? as f64;
    let width = row["width"].as_f64().ok_or("No Dock width")?;
    let slot = row["slot"].as_f64().ok_or("No Dock slot")?;
    let shelf = row["shelf"].as_f64().ok_or("No Dock shelf")?;
    Ok((
        (1280.0 - width) / 2.0 + 12.0 + (index + 0.5) * slot,
        900.0 - 7.0 - shelf / 2.0,
    ))
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let busy = ctx.opt.scenario == "dock-offer-busy";
    setup::environment(ctx)?;
    let _portal = portal::serve(
        ctx.vars
            .get("DBUS_SESSION_BUS_ADDRESS")
            .ok_or("Missing private bus")?,
    )?;
    let offer = setup::prepare(ctx, busy)?;
    let mut checks = if busy {
        busy::check(ctx, &offer)?
    } else {
        dispatch::check(ctx, &offer)?
    };
    finish(ctx, offer, &mut checks)
}
fn finish(ctx: &Context, offer: Offer, checks: &mut Vec<&'static str>) -> Result<()> {
    let Offer {
        originals,
        peer,
        dock,
        opened,
        ..
    } = offer;
    for (file, digest) in originals {
        need(hash(&file)? == digest, "Offered source bytes changed")?;
    }
    checks.push("Accepted and refused offers preserve original source bytes");
    ctx.picture("dock-offer.png")?;
    for name in ["dock.log", "peer.log"] {
        let log = fs::read_to_string(ctx.opt.output.join(name))?;
        need(
            ![
                "ReferenceError",
                "TypeError",
                "Binding loop",
                "Failed to load",
            ]
            .iter()
            .any(|term| log.contains(term)),
            format!("QML warning in {name}: {log}"),
        )?;
    }
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"launches":records(&opened)?,
        "final":state(ctx,&dock,"dockOffer")?,"peer":state(ctx,&peer,"offerPeer")?,
            "scope":"Actual private Wayland URI offers, installed Dock helper and Rust observer"}),
    )?;
    Ok(())
}
