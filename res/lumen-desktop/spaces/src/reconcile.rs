use super::{HashSet, Policy, Result, Value, json, new_id, number, string};
impl Policy {
    pub fn reconcile(&mut self, workspaces: &[Value], outputs: &[Value]) -> Result<()> {
        let before = self.state.clone();
        self.outputs.clear();
        let focused = self.connected(outputs)?;
        let previous = std::mem::take(&mut self.current);
        for workspace in workspaces {
            let name = string(workspace, "name")?;
            if name == "__i3_scratch" {
                continue;
            }
            let id = number(workspace, "id")?;
            let output = string(workspace, "output")?;
            let key = previous
                .get(&id)
                .cloned()
                .or_else(|| {
                    self.state["desktops"].as_object().and_then(|items| {
                        items
                            .iter()
                            .find(|(_, item)| item["name"] == name)
                            .map(|(key, _)| key.clone())
                    })
                })
                .unwrap_or_else(|| {
                    let key = new_id();
                    let ordinal = self.state["desktops"]
                        .as_object()
                        .into_iter()
                        .flat_map(|items| items.values())
                        .filter_map(|item| item["ordinal"].as_i64())
                        .max()
                        .unwrap_or(-1)
                        + 1;
                    self.state["desktops"][&key] = json!({"ordinal":ordinal,"recent":0});
                    key
                });
            self.state["desktops"][&key]["name"] = json!(name);
            self.state["desktops"][&key]["output"] = json!(output);
            self.state["desktops"][&key]["output_id"] = self
                .outputs
                .iter()
                .find(|(_, name)| name.as_str() == output)
                .map(|(id, _)| json!(id))
                .unwrap_or(Value::Null);
            self.current.insert(id, key);
        }
        self.workspaces = workspaces.to_vec();
        self.reconnect(focused);
        if self.state != before {
            self.save()?;
        }
        Ok(())
    }
    pub fn focus(&mut self, id: i64) -> Result<()> {
        if let Some(key) = self.current.get(&id) {
            let counter = self.state["counter"].as_i64().unwrap_or(0) + 1;
            self.state["counter"] = json!(counter);
            self.state["desktops"][key]["recent"] = json!(counter);
            self.save()?;
        }
        Ok(())
    }
    pub fn order(&self, output: Option<&str>) -> Vec<String> {
        let live = self.current.values().collect::<HashSet<_>>();
        let mut keys = self.state["desktops"]
            .as_object()
            .into_iter()
            .flat_map(|items| items.iter())
            .filter(|(key, item)| {
                (live.contains(key) || item["persistent"] == true)
                    && output.is_none_or(|o| item["output"] == o)
            })
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        if self.state["display_separate"] == false {
            if let Some(cohorts) = self.state["display_cohorts"].as_array() {
                return self.grouped(keys, cohorts);
            }
        }
        let recent = self.state["auto_reorder"] == true;
        keys.sort_by_key(|key| {
            let item = &self.state["desktops"][key];
            (
                if recent {
                    -item["recent"].as_i64().unwrap_or(0)
                } else {
                    item["ordinal"].as_i64().unwrap_or(0)
                },
                item["ordinal"].as_i64().unwrap_or(0),
            )
        });
        keys
    }
    fn reconnect(&mut self, focused: Option<String>) {
        let live = self.current.values().cloned().collect::<HashSet<_>>();
        let Some(items) = self.state["desktops"].as_object_mut() else {
            return;
        };
        for (key, item) in items {
            if item["persistent"] != true || live.contains(key) {
                continue;
            }
            let old = item["output_id"].as_str().unwrap_or("");
            if let Some(connector) = self.outputs.get(old) {
                item["output"] = json!(connector);
            } else if let Some(connector) = &focused {
                item["output"] = json!(connector);
                item["output_id"] = self
                    .outputs
                    .iter()
                    .find(|(_, name)| *name == connector)
                    .map(|(id, _)| json!(id))
                    .unwrap_or(Value::Null);
            }
        }
    }
    fn grouped(&self, keys: Vec<String>, cohorts: &Vec<Value>) -> Vec<String> {
        let mut cohorts = cohorts.clone();
        if self.state["auto_reorder"] == true {
            cohorts.sort_by_key(|cohort| {
                -cohort["members"]
                    .as_object()
                    .into_iter()
                    .flat_map(|members| members.values())
                    .filter_map(|key| key.as_str())
                    .map(|key| self.state["desktops"][key]["recent"].as_i64().unwrap_or(0))
                    .max()
                    .unwrap_or(0)
            });
        }
        let mut grouped = Vec::new();
        for key in cohorts.iter().flat_map(|cohort| {
            cohort["members"]
                .as_object()
                .into_iter()
                .flat_map(|members| members.values())
        }) {
            if let Some(key) = key.as_str() {
                if keys.iter().any(|item| item == key) && !grouped.iter().any(|item| item == key) {
                    grouped.push(key.to_owned());
                }
            }
        }
        let rest = keys
            .into_iter()
            .filter(|key| !grouped.contains(key))
            .collect::<Vec<_>>();
        grouped.extend(rest);
        return grouped;
    }
}
impl Policy {
    fn connected(&mut self, outputs: &[Value]) -> Result<Option<String>> {
        for output in outputs {
            if output["active"].as_bool() != Some(false) {
                self.outputs
                    .insert(Self::display(output)?, string(output, "name")?.into());
            }
        }
        let focused = outputs
            .iter()
            .find(|output| output["active"].as_bool() != Some(false) && output["focused"] == true)
            .and_then(|o| o["name"].as_str())
            .map(str::to_owned)
            .or_else(|| self.outputs.values().next().cloned());
        Ok(focused)
    }
}
