//! Actual managed X11 transfer using the production typed capture and codec.
use super::*;
use lumen_spaces::transfer as policy;
macro_rules! ipc { ($f:expr,$($arg:tt)*) => {{ let request=format!($($arg)*); $f.ipc(&request) }}; }
use capture_utils::Captured;
use capture_utils::{
    capture, current, floating, identity, origin, outputs, refuse, save, stable, visible_workspaces,
};
fn move_family(f: &mut Fixture, name: &str, child: bool, label: &str) -> Result<()> {
    let (captured, root, before_child) = family::preimage(f, name, child)?;
    let (visible, before_outputs) = family::dispatch(f, name, child, label, &captured)?;
    let (after, after_child, after_outputs) = family::observe(f, child, label, &visible)?;
    family::verify_root(&root, &after)?;
    family::verify_visibility(f, &visible, &before_outputs, &after_outputs)?;
    family::verify_child(&root, &before_child, &after, &after_child)?;
    let mut moved = vec![(0, 0)];
    if child {
        moved.push((0, 1));
    }
    // No focus request: the compositor must retain or repair the bystander target.
    f.type_only(1, 0, &moved)?;
    save(
        label,
        &json!({"capturedSnapshot":captured.snapshot,"command":captured.command,"rootBefore":root,"rootAfter":after,
                "childBefore":before_child,"childAfter":after_child,"focusedWorkspaceBefore":visible,
                "focusedWorkspaceAfter":current(f)?}),
    )
}
fn projection_command(node: &Value, enabled: bool) -> Result<String> {
    let _ = lumen_window_policy::projection::parse(node)?.ok_or("Projection metadata missing")?;
    let p = &node["lumen_all_desktops"];
    Ok(format!(
        "lumen_projection {} {} {} {} {} {} {}",
        i(node, "id")?,
        node["foreign_toplevel_identifier"]
            .as_str()
            .ok_or("Foreign identity missing")?,
        i(node, "pid")?,
        p["origin_workspace"]["id"]
            .as_str()
            .ok_or("Projection origin missing")?,
        p["origin_output"]["id"]
            .as_str()
            .ok_or("Projection output missing")?,
        p["revision"]
            .as_str()
            .ok_or("Projection revision missing")?,
        if enabled { "on" } else { "off" }
    ))
}
fn native_parent(tree: &Value, id: &Value) -> Option<Value> {
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = tree[key].as_array() {
            for child in children {
                if child["id"] == *id {
                    return Some(tree.clone());
                }
                if let Some(parent) = native_parent(child, id) {
                    return Some(parent);
                }
            }
        }
    }
    None
}
fn inactive_split_origin(f: &mut Fixture, original: &str) -> Result<()> {
    let (root, bystander, parent) = split::create(f)?;
    let inactive = split::move_to_inactive(f, original, &bystander, &parent)?;
    let (workspace, actual_parent) = split::record(f, &root)?;
    split::verify(
        f,
        original,
        &root,
        &parent,
        inactive,
        &workspace,
        &actual_parent,
    )?;
    split::retire(f, original, &root, &bystander, &parent, inactive)?;
    Ok(())
}
fn initialize_display_policy(f: &Fixture) -> Result<()> {
    let mut query = |args: &[&str]| split::query(f, args);
    let version = query(&["-t", "get_version"])?;
    let before = query(&["-t", "get_tree"])?;
    split::capability(&version, &before)?;
    let workspaces = query(&["-t", "get_workspaces"])?;
    let outputs = query(&["-t", "get_outputs"])?;
    let mut policy =
        lumen_spaces::Policy::open(PathBuf::from("/artifacts/transfer-desktop-policy.json"))?;
    policy.reconcile(
        workspaces.as_array().ok_or("Workspace array missing")?,
        outputs.as_array().ok_or("Output array missing")?,
    )?;
    let registration = lumen_spaces::display_runtime::synchronize(
        &mut policy,
        &mut query,
        Some(json!({"separateDisplays":true,"primaryDisplay":null})),
    )?;
    let after = query(&["-t", "get_tree"])?;
    save(
        "runtime-after-registration",
        &json!({"registration":registration,"tree":after}),
    )?;
    require(
        registration["applied"] == true && after["display_spaces"]["available"] == true,
        "Production display registration must establish an available independent session",
    )?;
    policy::snapshot(&after)?;
    Ok(())
}
pub(super) fn run(f: &mut Fixture, options: &Options) -> Result<()> {
    initialize_display_policy(f)?;
    let root = f.mapped(0, 0)?;
    if options.without_xres {
        scenarios::unknown(f, &root)?;
        return Ok(());
    }
    let original = scenarios::root_moves(f, &root)?;
    let xid = scenarios::map_child(f, &root, &original)?;
    scenarios::family(f, &root, &original)?;
    scenarios::stale(f, &root)?;
    for (index, label) in [(0, "projected-root"), (1, "projected-child")] {
        scenarios::project(f, index, label, &root)?;
        scenarios::clear(f, index, &root)?;
    }
    f.checks.push(
        "Unowned enabled root/member projection refuses typed and forged fresh native transfer until explicit clear");
    scenarios::foreign(f, xid)?;
    scenarios::reject_foreign(f, &root)?;
    scenarios::replace(f)?;
    Ok(())
}
mod capture_utils;
mod family;
mod scenarios;
mod split;
