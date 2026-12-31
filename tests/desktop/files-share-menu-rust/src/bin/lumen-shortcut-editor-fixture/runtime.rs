use super::*;

pub(super) fn bad_registry(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    fs::write(editor.config.join("shortcuts.json"), "{broken")?;
    let malformed = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        malformed["available"] == false && malformed["editable"] == false,
        "Malformed map did not fail closed",
    )?;
    evidence.push(json!({"case":"malformed map","response":malformed}));
    publish(&editor.initial["bundle"], editor.config)?;
    activate(
        &editor.initial["bundle"],
        editor.root,
        editor.manifest,
        editor.values,
    )?;
    Ok(())
}

pub(super) fn registry(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    for (name, registry_index, catalog_index) in [
        ("disabled catalog with old map", 0, 2),
        ("restored catalog with disabled map", 2, 0),
    ] {
        let registry_bundle = load(
            editor.manifest["states"][registry_index]["bundle"]
                .as_str()
                .unwrap(),
        )?;
        let catalog_bundle = load(
            editor.manifest["states"][catalog_index]["bundle"]
                .as_str()
                .unwrap(),
        )?;
        fs::write(
            editor.config.join("shortcuts.json"),
            fs::read(registry_bundle["registry"].as_str().unwrap())?,
        )?;
        fs::write(
            editor.config.join("shortcut-editor.json"),
            fs::read(catalog_bundle["editor"].as_str().unwrap())?,
        )?;
        let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        require(
            response["available"] == false && response["editable"] == false,
            "Skewed generation pair was accepted",
        )?;
        evidence.push(json!({"case":name,"response":response}));
    }
    publish(&editor.initial["bundle"], editor.config)?;
    Ok(())
}

pub(super) fn unconfirmed(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    for mode in ["old-provider", "invalid-config"] {
        fs::write(editor.root.join("runtime-mode"), mode)?;
        let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        require(
            response["runtimeConfirmed"] == false && response["editable"] == false,
            "Unvalidated compositor was advertised as active",
        )?;
        evidence.push(json!({"case":mode,"response":response}));
    }
    fs::write(editor.root.join("runtime-mode"), "")?;
    Ok(())
}

pub(super) fn stale(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    record: &std::path::Path,
) -> Result<()> {
    let mut stale = load(record)?;
    stale["epoch"]["start"] = json!("another-process-epoch");
    store(record, &stale)?;
    let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        response["runtimeConfirmed"] == false && response["editable"] == false,
        "Stale manager epoch was accepted",
    )?;
    evidence.push(json!({"case":"stale process epoch","response":response}));
    activate(
        &editor.initial["bundle"],
        editor.root,
        editor.manifest,
        editor.values,
    )?;
    Ok(())
}

pub(super) fn permissions(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    record: &std::path::Path,
) -> Result<()> {
    fs::set_permissions(record, fs::Permissions::from_mode(0o644))?;
    let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
    require(
        response["runtimeConfirmed"] == false,
        "Public runtime record accepted",
    )?;
    evidence.push(json!({"case":"unsafe witness permissions","response":response}));
    fs::set_permissions(record, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

pub(super) fn links(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    record: &std::path::Path,
) -> Result<()> {
    for linked in [false, true] {
        let backup = record.with_extension("original");
        fs::rename(record, &backup)?;
        if linked {
            std::os::unix::fs::symlink(&backup, record)?;
        } else {
            fs::hard_link(&backup, record)?;
        }
        let response = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        require(
            response["runtimeConfirmed"] == false && response["editable"] == false,
            "Linked runtime record accepted",
        )?;
        evidence.push(json!({"case":if linked {"symlink witness"} else {"multiply linked witness"},
                    "response":response}));
        fs::remove_file(record)?;
        fs::rename(&backup, record)?;
        activate(
            &editor.initial["bundle"],
            editor.root,
            editor.manifest,
            editor.values,
        )?;
    }
    Ok(())
}
