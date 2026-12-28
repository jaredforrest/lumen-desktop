use super::*;
impl Fixture {
    pub(super) fn focus(&self, r: &Ref) -> Result<()> {
        let ok: bool = self
            .proxy(r, "org.a11y.atspi.Component")?
            .call("GrabFocus", &())?;
        ensure(ok, "AT-SPI GrabFocus failed")
    }
    pub(super) fn action(&self, r: &Ref) -> Result<bool> {
        Ok(self
            .proxy(r, "org.a11y.atspi.Action")?
            .call("DoAction", &(0_i32,))?)
    }
    pub(super) fn disabled_action(&self, r: &Ref) -> Result<()> {
        let _ = self
            .proxy(r, "org.a11y.atspi.Action")?
            .call_method("DoAction", &(0_i32,))?;
        Ok(())
    }
    pub(super) fn edit(&self, r: &Ref, text: &str) -> Result<()> {
        let _ = self
            .proxy(r, "org.a11y.atspi.EditableText")?
            .call_method("SetTextContents", &(text,))?;
        Ok(())
    }
    pub(super) fn text(&self, r: &Ref) -> Result<String> {
        Ok(self
            .proxy(r, "org.a11y.atspi.Text")?
            .call("GetText", &(0_i32, -1_i32))?)
    }
    pub(super) fn subtree_names(&self, r: &Ref) -> Result<Vec<String>> {
        let mut result = Vec::new();
        let mut pending = VecDeque::from([r.clone()]);
        let mut seen = HashSet::new();
        while let Some(r) = pending.pop_front() {
            if !seen.insert(r.clone()) {
                continue;
            }
            let item = self.proxy(&r, "org.a11y.atspi.Accessible")?;
            let props = self.proxy(&r, "org.freedesktop.DBus.Properties")?;
            let name: OwnedValue = props.call("Get", &("org.a11y.atspi.Accessible", "Name"))?;
            result.push(String::try_from(name)?);
            let children: Vec<(String, OwnedObjectPath)> = item.call("GetChildren", &())?;
            for (n, p) in children {
                if p.as_str() != "/org/a11y/atspi/null" {
                    pending.push_back(Ref(n, p));
                }
            }
        }
        Ok(result)
    }
    pub(super) fn stale_action(&mut self, r: &Ref) -> Result<()> {
        self.expected_stale.insert(r.1.to_string());
        let mut record = json!({"path":r.1.as_str()});
        match self.action(r) {
            Ok(v) => record["accepted"] = json!(v),
            Err(e) => {
                let text = e.to_string();
                ensure(
                    text.contains("UnknownObject") || text.contains("UnknownMethod"),
                    format!("Unexpected stale action error: {text}"),
                )?;
                record["error"] = json!(if text.contains("UnknownObject") {
                    "org.freedesktop.DBus.Error.UnknownObject"
                } else {
                    "org.freedesktop.DBus.Error.UnknownMethod"
                });
            }
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.output("stale-actions.jsonl"))?;
        writeln!(file, "{record}")?;
        Ok(())
    }
    pub(super) fn tree_artifact(&self, name: &str) -> Result<()> {
        save(
            &self.output(name),
            &json!(self.tree()?.iter().map(Row::json).collect::<Vec<_>>()),
        )
    }
    pub(super) fn group_actions(&self) -> Result<Vec<Value>> {
        let path = self.output("group-requests.jsonl");
        if !path.exists() {
            return Ok(vec![]);
        }
        Ok(fs::read_to_string(path)?
            .lines()
            .filter_map(|s| serde_json::from_str::<Value>(s).ok())
            .filter(|v| v["action"] == "window-groups")
            .collect())
    }
    pub(super) fn native_windows(&self) -> Result<BTreeMap<String, Value>> {
        fn walk(v: &Value, m: &mut BTreeMap<String, Value>) {
            if v["app_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("accessibility-dock-"))
            {
                if let Some(n) = v["name"].as_str() {
                    m.insert(n.into(), v.clone());
                }
            }
            for key in ["nodes", "floating_nodes"] {
                if let Some(a) = v[key].as_array() {
                    for x in a {
                        walk(x, m);
                    }
                }
            }
        }
        let tree: Value = serde_json::from_str(&self.cmd(&["swaymsg", "-r", "-t", "get_tree"])?)?;
        let mut m = BTreeMap::new();
        walk(&tree, &mut m);
        Ok(m)
    }
}
