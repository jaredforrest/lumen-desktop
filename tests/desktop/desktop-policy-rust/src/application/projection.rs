use super::*;
#[derive(Clone, Copy)]
pub(super) struct Projection {
    enabled: bool,
    supported: bool,
}
impl Projection {
    pub(super) const ACTIVE: Self = Self {
        enabled: true,
        supported: true,
    };
    pub(super) const PENDING: Self = Self {
        enabled: true,
        supported: false,
    };
    pub(super) const OFF: Self = Self {
        enabled: false,
        supported: true,
    };
    pub(super) const UNSUPPORTED: Self = Self {
        enabled: false,
        supported: false,
    };
}
pub(super) fn projection(ctx: &Context, id: &Value, expected: Projection) -> Result<Value> {
    let Projection { enabled, supported } = expected;
    let node = native_id(ctx, id)?;
    let metadata = &node["lumen_all_desktops"];
    need(
        metadata["version"] == 1
            && metadata["enabled"] == enabled
            && metadata["supported"] == supported
            && metadata["revision"]
                .as_str()
                .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n.to_string() == s)),
        format!("Unexpected native projection facts for {id}: {metadata}"),
    )?;
    if supported {
        for key in [
            "origin_workspace",
            "origin_output",
            "effective_workspace",
            "effective_output",
        ] {
            need(
                metadata[key]["id"]
                    .as_str()
                    .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n > 0 && n.to_string() == s))
                    && metadata[key]["name"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty()),
                format!("Missing native placement {key}: {metadata}"),
            )?;
        }
        need(
            metadata["origin_output"] == metadata["effective_output"],
            "Projection cloned outputs",
        )?;
        need(
            metadata["projected"]
                == (metadata["origin_workspace"] != metadata["effective_workspace"]),
            "Incorrect projected placement fact",
        )?;
    }
    Ok(metadata.clone())
}
pub(super) fn await_projection(ctx: &Context, node: &Value, expected: Projection) -> Result<Value> {
    let result = wait("checked native presentation", || {
        match projection(ctx, &node["id"], expected) {
            Ok(value) => Ok(Some(value)),
            Err(error) => Err(error),
        }
    });
    if result.is_err() {
        let Projection { enabled, supported } = expected;
        save(
            &ctx.opt.output.join("projection-failure-tree.json"),
            &ctx.tree()?,
        )?;
        save(
            &ctx.opt.output.join("projection-failure-request.json"),
            &json!({"id":node["id"],"enabled":enabled,"supported":supported}),
        )?;
    }
    result
}
