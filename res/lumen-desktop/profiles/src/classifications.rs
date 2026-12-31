use super::{BTreeMap, BTreeSet, Path, PathBuf, Value, fs, ini_general, json, leaves, names};

pub(super) fn craft(manifest: &Value, home: &Path) -> Result<(Value, bool), String> {
    let mut craft = BTreeMap::new();
    let mut unclassified = false;
    let apps = manifest["craft"]
        .as_object()
        .ok_or("Missing craft classifications")?;
    for (app, files) in apps {
        let mut report = BTreeMap::new();
        for (name, fields) in files.as_object().ok_or("Craft files must be an object")? {
            let config = names(&fields["config"])?;
            let state = names(&fields["state"])?;
            if !config.is_disjoint(&state) {
                return Err("Config and state fields overlap".into());
            }
            let path = home
                .join(".local/state/lumen-desktop/apps")
                .join(app)
                .join(name);
            let value = if path.exists() {
                serde_json::from_slice(&fs::read(&path).map_err(|error| error.to_string())?)
                    .map_err(|error: serde_json::Error| error.to_string())?
            } else {
                json!({})
            };
            let mut paths = Vec::new();
            leaves(&value, "", &mut paths)?;
            let unexpected: Vec<String> = paths
                .into_iter()
                .filter(|key| {
                    !state
                        .iter()
                        .any(|field| key == field || key.starts_with(&format!("{field}.")))
                })
                .collect();
            unclassified |= !unexpected.is_empty();
            report.insert(
                name.clone(),
                json!({"retainedStatePresent":path.exists(),"unclassifiedStateFields":unexpected}),
            );
        }
        craft.insert(app.clone(), report);
    }
    Ok((json!(craft), unclassified))
}
pub(super) fn prism(prism: &Value, adapter: &Path) -> Result<(Value, bool), String> {
    let path = PathBuf::from(prism["path"].as_str().ok_or("Missing Prism path")?);
    let fields = ini_general(&path)?;
    let mut groups = BTreeMap::new();
    for category in ["config", "state", "cache"] {
        groups.insert(category, names(&prism[category])?);
    }
    for left in ["config", "state", "cache"] {
        for right in ["config", "state", "cache"] {
            if left != right && !groups[left].is_disjoint(&groups[right]) {
                return Err("Prism field groups overlap".into());
            }
        }
    }
    let known: BTreeSet<String> = groups
        .values()
        .flat_map(|group| group.iter().cloned())
        .collect();
    let unknown: Vec<String> = fields.difference(&known).cloned().collect();
    let counts: BTreeMap<&str, usize> = groups
        .iter()
        .map(|(key, group)| (*key, fields.intersection(group).count()))
        .collect();

    let report = json!({
            "present":path.exists(),
            "counts":counts,
            "unclassifiedFieldNames":unknown,
            "adapterInstalled":adapter.exists()
    });
    Ok((report, !unknown.is_empty()))
}
