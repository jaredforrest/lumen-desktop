use super::{Active, HashSet, LIMIT, Result, Value, json, text};
pub(super) fn existing(
    cohorts: &mut [Value],
    previous: &[Value],
    output_keys: &[String],
    active: &Active,
    preserve_visible: bool,
) -> Result<()> {
    let mut assigned = HashSet::<String>::new();
    if preserve_visible {
        for output in output_keys {
            let visible: Vec<&&Value> = active[output]
                .iter()
                .filter(|row| row["visible"] == true)
                .collect();
            if visible.len() != 1 {
                return Err("A connected display has no unique visible desktop".into());
            }
            let key = text(&visible[0]["logicalId"])
                .ok_or("Invalid visible desktop")?
                .to_owned();
            cohorts[0]["members"][output] = json!(key);
            assigned.insert(key);
        }
    }
    for (index, cohort) in cohorts.iter_mut().enumerate() {
        let Some(old) = previous.get(index) else {
            continue;
        };
        for output in output_keys {
            let Some(candidate) = old["members"][output].as_str() else {
                continue;
            };
            if cohort["members"][output].is_null()
                && !assigned.contains(candidate)
                && active[output]
                    .iter()
                    .any(|row| row["logicalId"] == candidate)
            {
                cohort["members"][output] = json!(candidate);
                assigned.insert(candidate.to_owned());
            }
        }
    }
    fill(cohorts, output_keys, active, &mut assigned);
    Ok(())
}
fn fill(
    cohorts: &mut [Value],
    output_keys: &[String],
    active: &Active,
    assigned: &mut HashSet<String>,
) {
    for output in output_keys {
        let remaining = active[output]
            .iter()
            .filter_map(|row| row["logicalId"].as_str())
            .filter(|key| !assigned.contains(*key))
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>();
        let mut remaining = remaining.into_iter();
        for cohort in cohorts.iter_mut() {
            if cohort["members"][output].is_null() {
                if let Some(key) = remaining.next() {
                    cohort["members"][output] = json!(key);
                    assigned.insert(key);
                }
            }
        }
    }
}
pub(super) fn missing(
    cohorts: &mut [Value],
    output_keys: &[String],
    count: usize,
    keys: &mut HashSet<String>,
    new_id: &mut impl FnMut() -> String,
) -> Result<Vec<Value>> {
    let missing = cohorts
        .iter()
        .flat_map(|cohort| {
            output_keys
                .iter()
                .filter(move |output| cohort["members"][*output].is_null())
        })
        .count();
    if count + missing > LIMIT {
        return Err("Coupled desktops require more than the 64-desktop budget; existing desktops are unchanged".into());
    }
    let mut created = Vec::new();
    for cohort in cohorts {
        for output in output_keys {
            if cohort["members"][output].is_null() {
                let key = new_id();
                if text(&json!(key)).is_none() || !keys.insert(key.clone()) {
                    return Err("Invalid generated desktop identity".into());
                }
                cohort["members"][output] = json!(key);
                created.push(
                    json!({"logicalId":key,"outputId":output,"name":format!("lumen:{key}"),
                    "persistent":true,"generated":true}),
                );
            }
        }
    }
    Ok(created)
}
pub(super) fn retain(
    cohorts: &mut Vec<Value>,
    previous: &[Value],
    output_keys: &[String],
    desktops: &[Value],
) -> Result<()> {
    let known: HashSet<&str> = desktops
        .iter()
        .filter_map(|row| row["logicalId"].as_str())
        .collect();
    let mut retained: HashSet<String> = cohorts
        .iter()
        .flat_map(|cohort| {
            cohort["members"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
        })
        .filter_map(|key| key.as_str().map(ToOwned::to_owned))
        .collect();
    for before in previous {
        let id = text(&before["id"]).ok_or("Invalid cohort identity")?;
        for (output, key) in before["members"]
            .as_object()
            .ok_or("Invalid cohort members")?
        {
            let key = text(key).ok_or("Invalid cohort member")?;
            if output_keys.contains(output) || !known.contains(key) || retained.contains(key) {
                continue;
            }
            let target = if let Some(index) = cohorts.iter().position(|cohort| cohort["id"] == id) {
                index
            } else {
                cohorts.push(json!({"id":id,"members":{}}));
                cohorts.len() - 1
            };
            cohorts[target]["members"][output] = json!(key);
            retained.insert(key.to_owned());
        }
    }
    Ok(())
}
