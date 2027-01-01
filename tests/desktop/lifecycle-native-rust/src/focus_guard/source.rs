use super::*;

pub(super) fn prepare(f: &mut Fixture) -> Result<(usize, Value, Value, Value, Value)> {
    f.launch(Path::new("wtype"), &["-s", "60000"], "keyboard.log")?;
    let path = f
        .options
        .relationships_client
        .clone()
        .ok_or("--relationships-client required")?;
    let client = f.launch_input(&path, "relationships.log")?;
    let a = node(f, "Relationship 0")?;
    let b = node(f, "Relationship 1")?;
    let modal = node(f, "Relationship 2")?;
    let other = node(f, "Relationship 3")?;
    let pid = f.processes[client].0.id();
    require(
        [&a, &b, &modal, &other].iter().all(|n| n["pid"] == pid),
        "Native client process witness mismatch",
    )?;
    focus(f, &other["id"])?;
    wait_true("actual native keyboard recipient ready", || {
        Ok(fs::read_to_string(f.options.output.join("relationships.log"))?.contains("enter 3\n"))
    })?;
    Ok((client, a, b, modal, other))
}

pub(super) fn empty_workspace(f: &mut Fixture, a: &Value) -> Result<()> {
    require(
        rpc(f, 7, "")?["native_focus_guard"] == 2,
        "Guard v2 not advertised",
    )?;
    yes(f, "workspace 19")?;
    wait_true("affirmative empty-workspace client focus", || {
        Ok(focused(&f.tree()?).is_err())
    })?;
    let empty_tree = f.tree()?;
    let empty_plan = native_focus_plan(&empty_tree, a["id"].as_i64().unwrap(), &[], true)?;
    let empty_packet = guard::packet(
        &empty_tree,
        &json!({"kind":"none"}),
        &empty_plan.target,
        &empty_plan.actions,
    )?;
    dispatch(f, &empty_packet, true, "positive-no-focused-client")?;
    require(
        focused(&f.tree()?)?["id"] == a["id"],
        "Affirmative empty source did not focus captured target",
    )?;
    Ok(())
}

pub(super) fn capture_layer(f: &mut Fixture, other: &Value) -> Result<(std::path::PathBuf, usize)> {
    focus(f, &other["id"])?;
    let layer_path = f.options.output.join("guard-layer.qml");
    fs::write(
        &layer_path,
        r##"import QtQuick
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
ShellRoot {
 PanelWindow {id:panel;implicitWidth:120;implicitHeight:80;visible:true;color:"#222222";
  WlrLayershell.namespace:"lumen-guard-source-test";
  WlrLayershell.layer:WlrLayer.Overlay;
  WlrLayershell.keyboardFocus:WlrKeyboardFocus.Exclusive
  Item{id:keys;focus:true;Component.onCompleted:forceActiveFocus()}
 }
 IpcHandler {
  target: "guardLayer"
  function status(): string {
   return JSON.stringify({active:keys.activeFocus && keys.Window.active,visible:panel.visible});
  }
 }
}
"##,
    )?;
    let layer = f.launch(
        Path::new("quickshell"),
        &["-p", layer_path.to_str().ok_or("Layer path")?],
        "guard-layer.log",
    )?;
    wait_true("owned exclusive layer actually owns keyboard focus", || {
        let state: Value = serde_json::from_str(&f.call(
            "quickshell",
            &[
                "-p",
                layer_path.to_str().unwrap(),
                "ipc",
                "call",
                "guardLayer",
                "status",
            ],
        )?)?;
        Ok(state["active"] == true && focused(&f.tree()?).is_err())
    })?;
    Ok((layer_path, layer))
}

pub(super) fn reject_false_none(
    f: &mut Fixture,
    a: &Value,
    layer_path: &std::path::Path,
    layer: usize,
) -> Result<()> {
    let layer_tree = f.tree()?;
    let layer_plan = native_focus_plan(&layer_tree, a["id"].as_i64().unwrap(), &[], true)?;
    let false_none = guard::packet(
        &layer_tree,
        &json!({"kind":"none"}),
        &layer_plan.target,
        &layer_plan.actions,
    )?;
    dispatch(f, &false_none, false, "focused-layer-is-not-none")?;
    let state: Value = serde_json::from_str(&f.call(
        "quickshell",
        &[
            "-p",
            layer_path.to_str().unwrap(),
            "ipc",
            "call",
            "guardLayer",
            "status",
        ],
    )?)?;
    require(
        state["active"] == true,
        "Rejected guard stole layer keyboard focus",
    )?;
    f.stop(layer)?;
    Ok(())
}

pub(super) fn focus_target(f: &mut Fixture, other: &Value, a: &Value) -> Result<()> {
    focus(f, &other["id"])?;
    let initial = captured(f, &a["id"], &[], true)?;
    dispatch(f, &initial, true, "positive-focus")?;
    wait_true("typed focus reaches exact native target", || {
        Ok(focused(&f.tree()?)?["id"] == a["id"])
    })?;
    Ok(())
}
