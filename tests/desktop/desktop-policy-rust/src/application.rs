use super::*;

fn sticky(ctx: &Context, name: &str, count: usize) -> Result<bool> {
    let rows = ctx.app(name)?;
    Ok(rows.len() == count && rows.iter().all(|row| row["sticky"] == true))
}
fn focused(ctx: &Context) -> Result<Option<Value>> {
    Ok(find_node(&ctx.tree()?, |n| {
        n["pid"].as_i64().is_some_and(|p| p > 0) && n["focused"] == true
    })
    .map(|n| n["id"].clone()))
}
fn assign(ctx: &Context, node: &Value, kind: &str, target: Option<Value>) -> Result<Value> {
    let before = focused(ctx)?;
    let state = ctx.status()?;
    let result = ctx.request(
        "assign",
        json!({"id":node["id"],"pid":node["pid"],"kind":kind,"target":target,
                "sessionEpoch":state["sessionEpoch"]}),
    )?;
    need(
        result.get("error").is_none(),
        format!("Assignment failed: {result}"),
    )?;
    need(focused(ctx)? == before, "Assignment stole native focus")?;
    Ok(result)
}
fn active_ui(ctx: &Context) -> Result<bool> {
    let value = ctx.ui()?;
    Ok(value["visible"] == true && value["busy"] == false && value["current"].is_object())
}
fn ui_ipc(ctx: &Context, method: &str, args: &[&str]) -> Result<String> {
    ctx.ipc(method, args)
}
fn watcher(ctx: &mut Context, name: &str) -> Result<usize> {
    let index = ctx.launch("lumen-spaces", &["watch"], &format!("{name}.log"), false)?;
    let log = ctx.opt.output.join(format!("{name}.log"));
    wait("spaces watcher ready", || {
        Ok((log.exists() && fs::read_to_string(&log)?.contains("ready")).then_some(()))
    })?;
    Ok(index)
}
fn native_id(ctx: &Context, id: &Value) -> Result<Value> {
    ctx.find(id)?
        .ok_or_else(|| fail(format!("Native window {id} disappeared")))
}
fn capability(version: &Value) -> Result<bool> {
    need(version.is_object(), "Invalid provider version response")?;
    if let Some(capabilities) = version.get("lumen_capabilities") {
        need(capabilities.is_object(), "Invalid provider capabilities")?;
    }
    match version.pointer("/lumen_capabilities/all_desktops_projection") {
        None => Ok(false),
        Some(value) if value.as_u64() == Some(1) => Ok(true),
        Some(_) => Err(fail("Unknown native projection capability")),
    }
}
mod projection;
use projection::{Projection, await_projection, projection};
fn placement(ctx: &Context, node: &Value) -> Result<Value> {
    let row = ctx.row(&node["id"])?;
    let native = native_id(ctx, &node["id"])?;
    Ok(
        json!({"id":native["id"],"pid":native["pid"],"foreign":native["foreign_toplevel_identifier"],
        "workspace":row["workspace"],"output":row["output"],"rect":native["rect"],"type":native["type"]}),
    )
}
pub fn run(ctx: &mut Context) -> Result<()> {
    let version = ctx.sway(&["-t", "get_version"])?;
    save(&ctx.opt.output.join("provider-version.json"), &version)?;
    if capability(&version)? {
        native::run(ctx)
    } else {
        // This branch requires a genuinely absent capability from the real provider.
        // Never rewrite the provider response to select legacy expectations.
        legacy::run(ctx)
    }
}
mod legacy;
mod native;
fn includes(rows: &[Value], grouped: &Value) -> bool {
    rows.iter().any(|group| {
        group["members"]
            .as_array()
            .is_some_and(|members| members.iter().any(|m| m["id"] == grouped["id"]))
    })
}

#[cfg(test)]
mod capability_tests {
    use super::*;
    #[test]
    fn capability_is_actual_versioned_and_fail_closed() {
        assert!(!capability(&json!({"human_readable":"legacy"})).unwrap());
        assert!(capability(&json!({"lumen_capabilities":{"all_desktops_projection":1}})).unwrap());
        for bad in [json!(true), json!("1"), json!(0), json!(2), Value::Null] {
            assert!(
                capability(&json!({"lumen_capabilities":{"all_desktops_projection":bad}})).is_err()
            );
        }
        assert!(capability(&Value::Null).is_err());
        assert!(capability(&json!({"lumen_capabilities":null})).is_err());
    }
}

fn fixture_hashes(ctx: &Context) -> Result<Value> {
    let src = ctx.repo.join("tests/desktop/desktop-policy-rust/src");
    let mut hashes = serde_json::Map::new();
    hashes.insert(
        "application.rs".into(),
        json!(hash(&src.join("application.rs"))?),
    );
    for dir in ["application", "application/native", "application/legacy"] {
        for entry in fs::read_dir(src.join(dir))? {
            let file = entry?.path();
            if file.extension().is_some_and(|e| e == "rs") {
                hashes.insert(path(file.strip_prefix(&src)?), json!(hash(&file)?));
            }
        }
    }
    Ok(Value::Object(hashes))
}

fn check_logs(ctx: &mut Context) -> Result<()> {
    save(&ctx.opt.output.join("final-tree.json"), &ctx.tree()?)?;
    for entry in fs::read_dir(&ctx.opt.output)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "log") {
            let content = fs::read_to_string(&path)?;
            need(
                ![
                    "ResourceWarning",
                    "Exception ignored",
                    "Binding loop",
                    "ReferenceError",
                    "TypeError",
                ]
                .iter()
                .any(|marker| content.contains(marker)),
                format!("Fixture log problem in {}", path.display()),
            )?;
        }
    }
    Ok(())
}
