use super::{Provider, Target, Value, call, json};

fn confirmed(request: &Value) -> Result<&serde_json::Map<String, Value>, String> {
    let object = request
        .as_object()
        .ok_or("An explicit app and resource confirmation is required.")?;
    if object.len() != 4
        || !["action", "id", "revision", "confirmed"]
            .iter()
            .all(|key| object.contains_key(*key))
        || object["confirmed"] != true
    {
        return Err("An explicit app and resource confirmation is required.".into());
    }
    Ok(object)
}
impl Provider {
    pub(super) async fn apply(&self, request: &Value) -> Result<Value, String> {
        let object = confirmed(request)?;
        let (rows, targets, _) = self.entries().await?;
        let id = object["id"].as_str().unwrap_or("");
        let row = rows.iter().find(|row| row["id"] == id).ok_or(
            "The saved decision changed. Refresh and confirm its current app and resource.",
        )?;
        if row["revision"] != object["revision"] {
            return Err(
                "The saved decision changed. Refresh and confirm its current app and resource."
                    .into(),
            );
        }
        let action = object["action"].as_str().unwrap_or("");
        if !row["actions"]
            .as_array()
            .is_some_and(|actions| actions.iter().any(|item| item == action))
        {
            return Err("This action is not supported for this saved decision.".into());
        }
        let target = targets.get(id).ok_or(
            "The saved decision changed. Refresh and confirm its current app and resource.",
        )?;

        self.change(target, action).await?;
        self.check_result(id, action).await
    }
    async fn change(&self, target: &Target, action: &str) -> Result<(), String> {
        let current = self.lookup(&target.table, &target.resource).await.map_err(
            |_| "The portal permission provider is unavailable or did not complete the request.",
        )?;
        if current.get(&target.app) != Some(&target.values) {
            return Err("The saved decision changed. Refresh before trying again.".into());
        }
        let proxy = self.proxy().await?;
        let result: Result<(), zbus::Error> = if action == "deny" {
            call(
                &proxy,
                "SetPermission",
                &(
                    target.table.as_str(),
                    false,
                    target.resource.as_str(),
                    target.app.as_str(),
                    vec!["no"],
                ),
            )
            .await
        } else {
            call(
                &proxy,
                "DeletePermission",
                &(
                    target.table.as_str(),
                    target.resource.as_str(),
                    target.app.as_str(),
                ),
            )
            .await
        };
        result.map_err(
            |_| "The portal permission provider is unavailable or did not complete the request.",
        )?;
        Ok(())
    }
    async fn check_result(&self, id: &str, action: &str) -> Result<Value, String> {
        let mut latest = self.snapshot().await?;
        let updated = latest["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|item| item["id"] == id));
        if action == "deny" && updated.is_none_or(|row| row["decision"] != "Denied")
            || action != "deny" && updated.is_some()
        {
            return Err("The provider did not confirm the requested change. Refresh to inspect its current state."
                    .into());
        }
        latest["message"] = json!(format!(
            "{} Existing capture may continue; stop it in the sharing app.",
            if action == "deny" {
                "Portal decision denied."
            } else {
                "Saved portal decision removed."
            }
        ));
        Ok(latest)
    }
}
