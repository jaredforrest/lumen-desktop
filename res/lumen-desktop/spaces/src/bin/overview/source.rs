use super::{Policy, Result, Value, transfer};
pub(super) fn unassigned_members(members: &[Value], assignments: &Value) -> Result<()> {
    let assignments = assignments
        .as_object()
        .ok_or("Desktop assignment metadata is invalid")?;
    for member in members {
        let application = Policy::application(member)
            .ok_or("Window family has an unknown application identity")?;
        let Some(assignment) = assignments.get(&application) else {
            continue;
        };
        let valid = assignment.as_object().is_some_and(|record| {
            record.len() == 2 && record.contains_key("kind") && record.contains_key("target_id")
        });
        if !valid {
            return Err("Desktop assignment metadata is invalid".into());
        }
        match assignment["kind"].as_str() {
            Some("none") if assignment["target_id"].is_null() => continue,
            Some("all") if assignment["target_id"].is_null() => {}
            Some("desktop" | "display")
                if assignment["target_id"]
                    .as_str()
                    .is_some_and(|target| !target.is_empty()) => {}
            _ => return Err("Desktop assignment metadata is invalid".into()),
        };
        return Err(
            "Remove desktop assignments from every window in this family before moving it".into(),
        );
    }
    Ok(())
}
pub(super) fn transfer_source(tree: &Value, wanted: &Value, assignments: &Value) -> Result<Value> {
    let (capture, members) = transfer::source_family(tree, wanted)?;
    unassigned_members(&members, assignments)?;
    Ok(capture)
}
