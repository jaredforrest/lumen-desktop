use super::*;

pub(super) fn preimage(
    f: &mut Fixture,
    name: &str,
    child: bool,
) -> Result<(Captured, Value, Option<Value>)> {
    let root_identity = f.mapped(0, 0)?;
    let child_identity = if child { Some(f.mapped(0, 1)?) } else { None };
    let captured = capture(f, &root_identity, name, false)?;
    let root = find_node(&captured.tree, &|node| node["id"] == root_identity["id"])
        .ok_or("Captured root preimage missing")?;
    let before_child = child_identity
        .as_ref()
        .map(|identity| {
            find_node(&captured.tree, &|node| node["id"] == identity["id"])
                .ok_or_else(|| fail("Captured child preimage missing"))
        })
        .transpose()?;
    Ok((captured, root, before_child))
}

pub(super) fn dispatch(
    f: &mut Fixture,
    name: &str,
    child: bool,
    label: &str,
    captured: &Captured,
) -> Result<(String, Value)> {
    let visible = current(f)?;
    let before_outputs = outputs(f)?;
    let reply = f.ipc(&captured.command)?;
    let after_ack = f.tree()?;
    save(
        &format!("{label}-ack"),
        &json!({"capturedTree":captured.tree,"outputsBefore":before_outputs,
        "capturedSnapshot":captured.snapshot,"command":captured.command,"reply":reply,
        "focusedWorkspaceBefore":visible,"treeAfterAcknowledgement":after_ack}),
    )?;
    require(
        reply
            .as_array()
            .is_some_and(|r| r.len() == 1 && r[0]["success"] == true),
        "Transfer not acknowledged",
    )?;
    wait("exact transferred native family", || {
        Ok((f.location(0, 0)?.as_deref() == Some(name)
            && (!child || f.location(0, 1)?.as_deref() == Some(name)))
        .then_some(()))
    })?;
    Ok((visible, before_outputs))
}

pub(super) fn observe(
    f: &mut Fixture,
    child: bool,
    label: &str,
    visible: &str,
) -> Result<(Value, Option<Value>, Value)> {
    let after = f.mapped(0, 0)?;
    let after_child = if child { Some(f.mapped(0, 1)?) } else { None };
    let after_outputs = outputs(f)?;
    save(
        &format!("{label}-settled"),
        &json!({"tree":f.tree()?,"outputs":after_outputs,
        "focusedWorkspaceBefore":visible,"focusedWorkspaceAfter":current(f)?}),
    )?;
    Ok((after, after_child, after_outputs))
}

pub(super) fn verify_root(root: &Value, after: &Value) -> Result<()> {
    require(
        identity(root) == identity(after),
        "Transfer replaced native root identity",
    )?;
    require(
        floating(root)? == floating(after)?,
        "Transfer changed native root layout role",
    )?;
    if floating(root)? {
        for size in ["width", "height"] {
            require(
                root["rect"][size] == after["rect"][size],
                "Floating root dimensions changed",
            )?;
        }
    }
    Ok(())
}

pub(super) fn verify_visibility(
    f: &mut Fixture,
    visible: &str,
    before_outputs: &Value,
    after_outputs: &Value,
) -> Result<()> {
    require(
        current(f)? == *visible,
        "Transfer changed keyboard-focus workspace",
    )?;
    require(
        visible_workspaces(before_outputs)? == visible_workspaces(after_outputs)?,
        "Transfer changed a visible output workspace",
    )?;
    Ok(())
}

pub(super) fn verify_child(
    root: &Value,
    before_child: &Option<Value>,
    after: &Value,
    after_child: &Option<Value>,
) -> Result<()> {
    if let (Some(before), Some(after_child)) = (before_child, after_child) {
        require(
            floating(before)? && floating(after_child)?,
            "Transfer changed floating child layout role",
        )?;
        require(
            identity(before) == identity(after_child),
            "Transfer replaced native child identity/parent",
        )?;
        for axis in ["x", "y"] {
            require(
                i(&before["rect"], axis)? - i(&root["rect"], axis)?
                    == i(&after_child["rect"], axis)? - i(&after["rect"], axis)?,
                "Family offset changed",
            )?;
        }
        for size in ["width", "height"] {
            require(
                before["rect"][size] == after_child["rect"][size],
                "Child dimensions changed",
            )?;
        }
    }
    Ok(())
}
