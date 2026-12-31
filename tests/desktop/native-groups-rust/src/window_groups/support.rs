use super::*;

pub(super) fn state(ctx: &Context) -> Result<Value> {
    ctx.groups()
}
pub(super) fn group(ctx: &Context, n: usize) -> Result<Value> {
    ctx.group(n)
}
pub(super) fn act(
    ctx: &Context,
    action: &str,
    tail: &str,
    success: bool,
    revision: Option<Value>,
) -> Result<()> {
    let rev = revision.unwrap_or(state(ctx)?["revision"].clone());
    let args = if tail.is_empty() {
        String::new()
    } else {
        format!(" {tail}")
    };
    ctx.sway(
        &format!("lumen_window groups {rev} {action}{args}"),
        success,
    )
}
pub(super) fn placement(ctx: &Context, n: usize) -> Result<Value> {
    let row = ctx.window(n)?.ok_or("Native window missing")?;
    fn workspace(node: &Value, id: &Value, current: Option<String>) -> Option<String> {
        let current = if node["type"] == "workspace" {
            node["name"].as_str().map(str::to_owned)
        } else {
            current
        };
        if node["id"] == *id {
            return current;
        }
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node[key].as_array() {
                for child in children {
                    if let Some(found) = workspace(child, id, current.clone()) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    let tree = ctx.native("get_tree")?;
    Ok(
        json!({"workspace":workspace(&tree,&row["id"],None),"rect":row["rect"],"floating":row.get("floating")}),
    )
}
pub(super) fn keyboard_recipient(ctx: &Context, target: usize) -> Result<()> {
    let log = ctx.opt.output.join("client.log");
    let before = fs::read_to_string(&log)?.len();
    ctx.key(&["x"])?;
    wait("keyboard recipient", || {
        let source = fs::read_to_string(&log)?;
        let keys = source
            .get(before..)
            .unwrap_or("")
            .lines()
            .filter(|line| line.starts_with("key ") && line.ends_with(" 1"))
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return Ok(None);
        }
        ensure(
            keys.iter()
                .all(|line| line.split_whitespace().nth(1) == Some(&target.to_string()[..])),
            format!("Wrong keyboard recipient: {keys:?}"),
        )?;
        Ok(Some(()))
    })
}
pub(super) fn group_hidden(group: &Value) -> Result<bool> {
    Ok(group["members"]
        .as_array()
        .ok_or("Members")?
        .iter()
        .all(|m| truth(&m["group_hidden"])))
}
pub(super) fn independent_state(row: &Value) -> Value {
    let mut value = row["lumen_state"].clone();
    if let Some(map) = value.as_object_mut() {
        map.remove("group_hidden");
        map.remove("group_member");
    }
    value
}
#[cfg(test)]
mod independent_state_tests {
    use super::*;

    #[test]
    fn group_disable_cannot_hide_independent_state_changes() {
        let before = json!({"lumen_state":{"version":1,"group_hidden":true,"group_member":true,"hidden":true,
                    "minimised":true,"desktop_hidden":false,"restore_workspace":"1","restore_workspaces":["1"]}});
        let mut off = before.clone();
        off["lumen_state"]["group_hidden"] = json!(false);
        off["lumen_state"]["group_member"] = json!(false);
        assert_eq!(independent_state(&before), independent_state(&off));
        for field in ["hidden", "minimised", "desktop_hidden"] {
            let mut mutated = off.clone();
            mutated["lumen_state"][field] = json!(!off["lumen_state"][field].as_bool().unwrap());
            assert_ne!(
                independent_state(&before),
                independent_state(&mutated),
                "{field}"
            );
        }
        let mut mutated = off.clone();
        mutated["lumen_state"]["restore_workspaces"] = json!(["2"]);
        assert_ne!(independent_state(&before), independent_state(&mutated));
    }
}
