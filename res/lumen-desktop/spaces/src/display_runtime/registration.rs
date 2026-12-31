use super::{HashMap, Policy, Result, Value, display_policy, json};
pub(super) fn update(
    policy: &mut Policy,
    desired: &Value,
    outputs: &[Value],
    native: &Value,
) -> Result<()> {
    let before = policy.state.clone();
    policy.state["display_separate"] = desired["separateDisplays"].clone();
    if policy.state["automatic_primary"].is_null() {
        let automatic = display_policy::primary(None, None, outputs)?
            .ok_or("No connected main display is available")?;
        policy.state["automatic_primary"] = json!(display_policy::display_identity(automatic)?);
    }
    if desired["separateDisplays"] == false {
        couple(policy, native, outputs)?;
    }
    if policy.state != before {
        policy.save()?;
    }
    Ok(())
}
fn couple(policy: &mut Policy, native: &Value, outputs: &[Value]) -> Result<()> {
    let prior = policy.state["display_cohorts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let planned = display_policy::plan(
        prior.clone(),
        &policy.catalog(),
        outputs,
        native["coupled"] != true || prior.is_empty(),
        || uuid::Uuid::new_v4().to_string(),
    )?;
    if planned["cohorts"] != policy.state["display_cohorts"] {
        policy.state["display_cohort_provenance"] = planned["provenance"].clone();
    }
    policy.state["display_cohorts"] = planned["cohorts"].clone();
    for created in planned["created"].as_array().into_iter().flatten() {
        let count = policy.state["created_counter"].as_u64().unwrap_or(0) + 1;
        policy.state["created_counter"] = json!(count);
        let id = created["logicalId"]
            .as_str()
            .ok_or("Invalid generated desktop identity")?;
        let output_id = created["outputId"]
            .as_str()
            .ok_or("Invalid generated output identity")?;
        let output = policy
            .outputs
            .get(output_id)
            .ok_or("The desktop display is disconnected")?;
        let ordinal = policy.state["desktops"]
            .as_object()
            .into_iter()
            .flat_map(|items| items.values())
            .filter_map(|item| item["ordinal"].as_i64())
            .max()
            .unwrap_or(-1)
            + 1;
        policy.state["desktops"][id] = json!({"name":created["name"],"output":output,
                "output_id":output_id,"persistent":true,"generated":true,"label":format!("Desktop {count}"),
                "ordinal":ordinal,"recent":0});
    }
    Ok(())
}
pub(super) fn cohorts(policy: &Policy, desired: &Value, active: usize) -> Result<Vec<Value>> {
    let mut cohorts = Vec::new();
    let by_native: HashMap<&str, i64> = policy
        .current
        .iter()
        .map(|(id, key)| (key.as_str(), *id))
        .collect();
    if desired["separateDisplays"] == false {
        for cohort in policy.state["display_cohorts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let mut members = Vec::new();
            for (output_id, key) in cohort["members"]
                .as_object()
                .ok_or("Invalid cohort members")?
            {
                let Some(output_name) = policy.outputs.get(output_id) else {
                    continue;
                };
                let key = key.as_str().ok_or("Invalid cohort member")?;
                let item = &policy.state["desktops"][key];
                if item.is_null() {
                    return Err("A coupled desktop was retired; refresh before applying".into());
                }
                members.push(json!({"output":output_name,"name":item["name"],
                    "id":by_native.get(key).map(ToString::to_string)}));
            }
            if !members.is_empty() {
                if members.len() != active {
                    return Err(
                        "Incomplete display context; existing desktops are unchanged".into(),
                    );
                }
                cohorts.push(json!({"id":cohort["id"],"members":members}));
            }
        }
    }
    Ok(cohorts)
}
