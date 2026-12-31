use super::*;

pub(super) fn invalid(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    for (name, req) in [
        (
            "stale generation",
            request("set", json!("Mod4+Control+x"), json!("stale")),
        ),
        (
            "protected pair",
            json!({"action":"disable","id":"default.1","generation":invoke(editor.helper,&json!({"action":"status"}),
                        editor.values)?["generation"]}),
        ),
        (
            "alias collision",
            request(
                "set",
                json!("Super+Ctrl+Shift+F"),
                invoke(editor.helper, &json!({"action":"status"}), editor.values)?["generation"]
                    .clone(),
            ),
        ),
    ] {
        let response = invoke(editor.helper, &req, editor.values)?;
        require(
            response["exitSuccess"] == false && !editor.root.join("calls.jsonl").exists(),
            "Invalid edit mutated settings",
        )?;
        evidence.push(json!({"case":name,"response":response}));
    }
    Ok(())
}

pub(super) fn security(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    let security = invoke(
        editor.helper,
        &request(
            "set",
            json!("Super+Ctrl+F12"),
            invoke(editor.helper, &json!({"action":"status"}), editor.values)?["generation"]
                .clone(),
        ),
        editor.values,
    )?;
    require(
        security["exitSuccess"] == false && !editor.root.join("calls.jsonl").exists(),
        "Security reservation was silently overridden",
    )?;
    evidence.push(json!({"case":"security reservation","response":security}));
    Ok(())
}

pub(super) fn physical(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    let physical = invoke(
        editor.helper,
        &request(
            "set",
            json!("Mod4+Control+f"),
            invoke(editor.helper, &json!({"action":"status"}), editor.values)?["generation"]
                .clone(),
        ),
        editor.values,
    )?;
    require(
        physical["exitSuccess"] == false
            && physical["error"]
                .as_str()
                .is_some_and(|e| e.contains("physically overlaps"))
            && !editor.root.join("calls.jsonl").exists(),
        "Unverified existing native command was excluded from physical preflight",
    )?;
    require(
        fs::read_dir(editor.root.join("runtime/lumen-shortcut-settings"))?.all(|entry| {
            entry.is_ok_and(|e| {
                !e.file_name()
                    .to_string_lossy()
                    .starts_with("physical-candidate-")
            })
        }),
        "Preflight refusal retained an owned candidate file",
    )?;
    evidence.push(json!({"case":"actual native physical overlap refuses before mutation and cleans candidate",
                "response":physical}));
    Ok(())
}

pub(super) fn mutations(editor: &Editor, evidence: &mut Vec<Value>) -> Result<()> {
    for (action, chord, index) in [
        ("set", json!("Mod4+Control+x"), 1),
        ("disable", Value::Null, 2),
        ("restore", Value::Null, 0),
    ] {
        let current = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        let response = invoke(
            editor.helper,
            &request(action, chord, current["generation"].clone()),
            editor.values,
        )?;
        require(
            response["exitSuccess"] == true
                && response["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("confirmed")),
            "Actual effective map did not confirm edit",
        )?;
        require(
            load(editor.root.join("settings.json"))?
                == editor.manifest["states"][index]["settings"],
            "Wrong authoritative section",
        )?;
        let expected = load(
            editor.manifest["states"][index]["bundle"]
                .as_str()
                .ok_or("Bundle")?,
        )?;
        require(
            fs::read(editor.config.join("shortcuts.json"))?
                == fs::read(expected["registry"].as_str().ok_or("Registry")?)?,
            "Effective module generation mismatch",
        )?;
        evidence.push(json!({"case":action,"response":response}));
    }
    Ok(())
}

pub(super) fn bundles(editor: &Editor) -> Result<(Value, Value)> {
    let default_bundle = load(editor.initial["bundle"].as_str().unwrap())?;
    let new_bundle = load(editor.manifest["states"][1]["bundle"].as_str().unwrap())?;
    require(
        default_bundle["dispatch"]["Mod4+Control+f"] == new_bundle["dispatch"]["Mod4+Control+x"],
        "Rebinding changed captured command identity",
    )?;
    Ok((default_bundle, new_bundle))
}
