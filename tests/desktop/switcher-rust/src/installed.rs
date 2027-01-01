use super::*;
use regex::Regex;
use serde_json::Map;

fn audit(ctx: &Context, shell: u32, method: &str, args: &[&str]) -> Result<String> {
    let pid = shell.to_string();
    let mut all = vec!["ipc", "--pid", pid.as_str(), "call", "switchAudit", method];
    all.extend(args);
    ctx.named("quickshell", &all)
}
fn status(ctx: &Context, shell: u32) -> Result<Value> {
    Ok(serde_json::from_str(&audit(ctx, shell, "status", &[])?)?)
}
fn focused(ctx: &Context, identities: &BTreeMap<String, Value>) -> Result<Option<String>> {
    let Some(node) = ctx.windows()?.into_iter().find(|w| w["focused"] == true) else {
        return Ok(None);
    };
    let title = node["name"].as_str().ok_or("Focused title missing")?;
    if let Some(expected) = identities.get(title) {
        ensure(
            *expected == json!([node["id"], node["pid"]]),
            format!("Wrong native identity for {title}"),
        )?;
    }
    Ok(Some(title.into()))
}
pub(super) fn focus(ctx: &Context, shell: u32, title: &str) -> Result<()> {
    ctx.focus(title)?;
    wait(&format!("shell focus {title}"), || {
        Ok((status(ctx, shell)?["active"] == title).then_some(()))
    })?;
    let target = ctx.find(title)?.ok_or("Focused native window missing")?["id"].clone();
    wait(&format!("broker source focus {title}"), || {
        let state = status(ctx, shell)?;
        Ok((state["nativeObservation"]["source"]["kind"] == "native"
            && state["nativeObservation"]["source"]["conId"] == target)
            .then_some(()))
    })
}
pub(super) fn native_selection(
    state: &Value,
    identities: &BTreeMap<String, Value>,
    title: &str,
) -> Result<()> {
    ensure(
        state["picker"]["nativeCapture"]["conId"] == identities[title][0],
        format!("Preview did not capture exact native {title}: {state}"),
    )
}
mod windows;
use windows::*;
pub(super) fn held(
    ctx: &mut Context,
    shell: u32,
    reverse: bool,
    repeat: usize,
) -> Result<(held_keyboard::Held, i64, u64)> {
    let commits = status(ctx, shell)?["picker"]["commits"]
        .as_i64()
        .ok_or("Commit count missing")?;
    let events = fs::metadata(ctx.opt.output.join("native-events.jsonl"))?.len();
    Ok((
        held_keyboard::Held::start(ctx, reverse, repeat)?,
        commits,
        events,
    ))
}
pub(super) fn preview(
    ctx: &Context,
    shell: u32,
    identities: &BTreeMap<String, Value>,
    commits: i64,
    offset: u64,
) -> Result<Value> {
    let state = wait("switcher preview", || {
        let v = status(ctx, shell)?;
        Ok((v["picker"]["visible"] == true).then_some(v))
    })?;
    ensure(
        matches!(focused(ctx, identities)?.as_deref(), None | Some("A1")),
        "Preview changed native document focus",
    )?;
    ensure(state["picker"]["commits"] == commits, "Preview committed")?;
    pause(150);
    let bytes = fs::read(ctx.opt.output.join("native-events.jsonl"))?;
    for line in bytes
        .get(offset as usize..)
        .unwrap_or_default()
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
    {
        let event: Value = serde_json::from_slice(line)?;
        if event["change"] == "focus" {
            ensure(
                event["container"]["id"] == identities["A1"][0],
                "Preview focused another native window",
            )?;
        }
    }
    Ok(state)
}
mod fallback;
mod gestures;
mod replacement;
mod setup;
type Identities = BTreeMap<String, Value>;
type Results = Map<String, Value>;
fn isolate(ctx: &Context, out: &Path) -> Result<PathBuf> {
    let assets = out.join("assets");
    copy_tree(
        Path::new(
            ctx.vars
                .get("LUMEN_DESKTOP_ASSETS")
                .ok_or("Installed assets missing")?,
        ),
        &assets,
    )?;
    let source = assets.join("shell");
    ctx.named(
        "lumen-fixture-providers",
        &["isolate", &path(&source), &path(&out)],
    )?;
    let qml = source.join("shell.qml");
    let original = fs::read_to_string(&qml)?;
    let needle = "        window.activate();";
    ensure(
        original.matches(needle).count() == 1,
        "Installed activation seam changed",
    )?;
    let mut modified = original.replacen(
        needle,
        "        if(!switchAuditSuppressActivation)window.activate();",
        1,
    );
    let end = modified.rfind('}').ok_or("Shell root missing")?;
    modified.insert_str(end,"\n property bool switchAuditSuppressActivation:false\n IpcHandler {target:\
        \"switchAudit\"\n function suppressActivation(value:bool):void{root.switchAuditSuppressActivation=value;\
        }\n function focusCaptured(title:string):void{const target=root.windows.find(w=>w.title===title);if(\
        target)root.focusWindow(target);}\n function status():string{return JSON.stringify({picker:JSON.parse(\
        applicationSwitcher.status()),active:root.active?root.active.title:\"\",\
        nativeObservation:root.nativeWindowObservation,error:root.applicationCommandError,\
        windows:root.windows.map(w=>({title:w.title,app:w.appId,minimized:w.minimized})),\
        creation:root.windowCreationOrder.map(w=>w.title)});}\n }\n");
    if ctx.opt.scenario == "layout" {
        let end = modified.rfind('}').ok_or("Shell root missing")?;
        modified.insert_str(end, include_str!("../layout-audit.qml"));
    }
    fs::write(&qml, modified)?;
    Ok(source)
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let out = ctx.opt.output.clone();
    setup::configure(ctx);
    let source = isolate(ctx, &out)?;
    let (pidfile, action) = setup::route(ctx, &out)?;
    let swayconf = setup::compositor(ctx, &out, &action)?;
    let shell = setup::launch(ctx, &source, &pidfile)?;
    let mut identities: BTreeMap<String, Value> = BTreeMap::new();
    let mut results = Map::new();
    initial_windows(ctx, shell, &mut identities)?;
    if ctx.opt.scenario == "layout" {
        return super::layout::run(ctx, shell, &identities, &swayconf, &action);
    }
    gestures::run(ctx, shell, &mut identities, &mut results)?;
    fallback::run(ctx, shell, &mut identities, &mut results)?;
    replacement::run(ctx, shell, &mut identities, &mut results)?;
    results.insert("nativeIdentities".into(), serde_json::to_value(identities)?);
    save(&out.join("result.json"), &Value::Object(results))?;
    println!("PASS installed native switcher and same-app cycling");
    Ok(())
}
fn initial_windows(ctx: &mut Context, shell: u32, identities: &mut Identities) -> Result<()> {
    wait("full shell", || {
        Ok((status(ctx, shell)?["picker"]["phase"] == "closed").then_some(()))
    })?;
    for (title, id) in [
        ("A1", "lumen-fixture-a"),
        ("A2", "lumen-fixture-a"),
        ("A3", "lumen-fixture-a"),
        ("B", "lumen-fixture-b"),
        ("C", "lumen-fixture-c"),
    ] {
        app(ctx, shell, identities, title, id)?;
    }
    for title in ["C", "B", "A1"] {
        focus(ctx, shell, title)?;
    }
    wait("initial native observation", || {
        let s = status(ctx, shell)?;
        let observation = &s["nativeObservation"];
        Ok((observation["source"]["conId"] == identities["A1"][0]
            && observation["captures"]
                .as_array()
                .is_some_and(|r| r.len() == 5))
        .then_some(()))
    })?;
    Ok(())
}
