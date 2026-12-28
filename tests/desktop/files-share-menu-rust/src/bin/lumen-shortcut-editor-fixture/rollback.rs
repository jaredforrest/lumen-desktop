use super::*;

pub(super) fn verify_failure(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
    mode: &str,
    response: &Value,
) -> Result<()> {
    require(
        response["exitSuccess"] == false && response["message"].is_null(),
        "Failed deployment claimed apply",
    )?;
    let calls = fs::read_to_string(editor.root.join("calls.jsonl"))?;
    require(
        calls.lines().count() == if mode == "reject" { 1 } else { 2 },
        "Rollback invocation count changed",
    )?;
    if mode != "rollback-fail" {
        require(
            load(editor.root.join("settings.json"))? == editor.initial["settings"],
            "Previous settings not retained/restored",
        )?;
    } else {
        require(
            response["error"]
                .as_str()
                .is_some_and(|m| m.contains("rollback failed")),
            "Rollback uncertainty hidden",
        )?;
    }
    require(
        fs::read(editor.config.join("shortcuts.json"))?
            == fs::read(default_bundle["registry"].as_str().unwrap())?,
        "Failed deployment changed effective map",
    )?;
    evidence.push(json!({"case":mode,"response":response,"calls":calls}));
    Ok(())
}

pub(super) fn refusals(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
) -> Result<()> {
    for mode in ["reject", "no-confirm", "rollback-fail"] {
        fs::write(editor.root.join("mode"), mode)?;
        let _ = fs::remove_file(editor.root.join("calls.jsonl"));
        let current = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        let response = invoke(
            editor.helper,
            &request(
                "set",
                json!("Mod4+Control+x"),
                current["generation"].clone(),
            ),
            editor.values,
        )?;
        rollback::verify_failure(editor, evidence, default_bundle, mode, &response)?;

        store(
            editor.root.join("settings.json"),
            &editor.initial["settings"],
        )?;
    }
    Ok(())
}

pub(super) fn verify_malformed(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
    new_bundle: &Value,
    mode: &str,
    response: &Value,
) -> Result<()> {
    require(
        response["exitSuccess"] == false && response["message"].is_null(),
        "Uncertain transport claimed successful application",
    )?;
    let calls = fs::read_to_string(editor.root.join("calls.jsonl")).unwrap_or_default();
    require(
        calls.lines().count() == usize::from(mode != "flood-read"),
        "Uncertain mutation triggered blind rollback",
    )?;
    require(
        load(editor.root.join("settings.json"))?
            == if mode == "flood-read" {
                editor.initial["settings"].clone()
            } else {
                editor.manifest["states"][1]["settings"].clone()
            },
        "Uncertain transport lost authoritative outcome",
    )?;
    let expected_bundle = if mode == "malformed-mutation" {
        new_bundle
    } else {
        default_bundle
    };
    require(
        fs::read(editor.config.join("shortcuts.json"))?
            == fs::read(expected_bundle["registry"].as_str().unwrap())?,
        "Uncertain transport overwrote published generation",
    )?;
    evidence.push(json!({"case":mode,"response":response,"calls":calls}));
    Ok(())
}

pub(super) fn malformed(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
    new_bundle: &Value,
) -> Result<()> {
    for mode in ["flood-read", "flood-mutation", "malformed-mutation"] {
        fs::write(editor.root.join("mode"), mode)?;
        let _ = fs::remove_file(editor.root.join("calls.jsonl"));
        let current = invoke(editor.helper, &json!({"action":"status"}), editor.values)?;
        let response = invoke(
            editor.helper,
            &request(
                "set",
                json!("Mod4+Control+x"),
                current["generation"].clone(),
            ),
            editor.values,
        )?;
        rollback::verify_malformed(
            editor,
            evidence,
            default_bundle,
            new_bundle,
            mode,
            &response,
        )?;

        store(
            editor.root.join("settings.json"),
            &editor.initial["settings"],
        )?;
        publish(&editor.initial["bundle"], editor.config)?;
        activate(
            &editor.initial["bundle"],
            editor.root,
            editor.manifest,
            editor.values,
        )?;
    }
    Ok(())
}
