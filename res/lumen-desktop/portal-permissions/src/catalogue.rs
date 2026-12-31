use super::{
    CATALOGUE, HashMap, Provider, SCOPE, Target, Value, call, digest, identity, json,
    not_found, revision, safe_name,
};

impl Provider {
    pub(super) async fn entries(
        &self,
    ) -> Result<(Vec<Value>, HashMap<String, Target>, Vec<Value>), String> {
        let proxy = self.proxy().await?;
        let mut rows = Vec::new();
        let mut targets = HashMap::new();
        let mut coverage = Vec::new();
        for &(table, fixed, capability) in CATALOGUE {
            let listed = if let Some(resource) = fixed {
                Ok(vec![resource.to_owned()])
            } else {
                call::<Vec<String>, _>(&proxy, "List", &(table,)).await
            };
            let resources = match listed {
                Ok(resources) => resources,
                Err(error) if not_found(&error) => {
                    coverage.push(json!({"capability":capability,"state":"available","count":0}));
                    continue;
                }
                Err(_) => {
                    coverage.push(json!({"capability":capability,"state":"unavailable","count":0}));
                    continue;
                }
            };
            let Some((scoped_rows, scoped_targets)) = self
                .permissions(table, fixed.is_none(), capability, resources)
                .await
            else {
                coverage.push(json!({"capability":capability,"state":"unavailable","count":0}));
                continue;
            };
            let count = scoped_rows.len();
            rows.extend(scoped_rows);
            targets.extend(scoped_targets);
            coverage.push(json!({"capability":capability,"state":"available","count":count}));
        }
        rows.sort_by_key(|row| {
            (
                row["capability"].as_str().unwrap_or("").to_owned(),
                row["appId"].as_str().unwrap_or("").to_owned(),
                row["resource"].as_str().unwrap_or("").to_owned(),
            )
        });
        Ok((rows, targets, coverage))
    }

    async fn permissions(
        &self,
        table: &str,
        saved: bool,
        capability: &str,
        resources: Vec<String>,
    ) -> Option<(Vec<Value>, HashMap<String, Target>)> {
        let mut scoped_rows = Vec::new();
        let mut scoped_targets = HashMap::new();
        for resource in resources {
            let permissions = match self.lookup(table, &resource).await {
                Ok(permissions) => permissions,
                Err(error) if not_found(&error) => continue,
                Err(_) => {
                    return None;
                }
            };
            for (app, values) in permissions {
                let id = identity(table, &resource, &app);

                let target = Target {
                    table: table.into(),
                    resource: resource.clone(),
                    app,
                    values,
                };
                scoped_rows.push(target.row(&id, &self.owner, self.version, saved, capability));
                scoped_targets.insert(id, target);
            }
        }
        Some((scoped_rows, scoped_targets))
    }
    pub(super) async fn snapshot(&self) -> Result<Value, String> {
        let (rows, _, coverage) = self.entries().await?;
        Ok(
            json!({"available":true,"version":self.version,"rows":rows,"coverage":coverage,"scope":SCOPE}),
        )
    }
}
impl Target {
    fn row(&self, id: &str, owner: &str, version: u32, saved: bool, capability: &str) -> Value {
        let Self {
            app,
            values,
            resource,
            ..
        } = self;
        let known = values.len() == 1 && matches!(values[0].as_str(), "yes" | "no" | "ask");
        let named = safe_name(app);
        let mut actions = Vec::new();
        if named && known {
            if !saved && values[0] != "no" {
                actions.push("deny");
            }
            if version >= 2 {
                actions.push(if saved { "forget" } else { "reset" });
            }
        }
        let label = if known {
            match values[0].as_str() {
                "yes" => "Allowed",
                "no" => "Denied",
                _ => "Ask",
            }
        } else {
            "Unrecognised decision"
        };
        let detail = if !named {
            "The provider has no distinct app ID. This entry cannot safely identify one client."
        } else if !known {
            "Unrecognised provider format. This entry is read-only."
        } else if saved {
            "Forgets this saved session only. It does not stop active sharing."
        } else {
            "Applies to future portal requests. Existing device access may continue."
        };
        json!({"id":id,"appId":if named {app.as_str()} else {""},"appName":if named {app.as_str()}
                else {"Unidentified portal app"},"capability":capability,
                        "resource":if saved {format!("Session {}", &digest(resource)[..16])}
                        else {resource.clone()},"decision":label,
                        "revision":revision(owner,id,values),"actions":actions,"detail":detail})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(app: &str, decision: &str, version: u32, saved: bool) -> Value {
        let target = Target {
            table: "test".into(),
            resource: "sensitive-resource".into(),
            app: app.into(),
            values: vec![decision.into()],
        };
        target.row("id", ":1", version, saved, "test")
    }
    #[test]
    fn unrecognised_and_anonymous_permissions_are_read_only() {
        assert_eq!(row("", "yes", 2, false)["actions"], json!([]));
        assert_eq!(row("app", "other", 2, false)["actions"], json!([]));
    }
    #[test]
    fn permissions_depend_on_provider_version_and_resource_type() {
        assert_eq!(row("app", "yes", 1, false)["actions"], json!(["deny"]));
        assert_eq!(row("app", "no", 2, false)["actions"], json!(["reset"]));
        let session = row("app", "yes", 2, true);
        assert_eq!(session["actions"], json!(["forget"]));
        assert!(!session.to_string().contains("sensitive-resource"));
    }
}
