use super::*;

impl Native {
    pub(super) fn cdp(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Value> {
        self.browser.as_mut().ok_or("browser")?.request(
            method,
            params,
            session,
            Duration::from_secs(5),
        )
    }
    pub(super) fn evaluate_session(&mut self, expression: &str, session: &str) -> Result<Value> {
        let value = self.cdp(
            "Runtime.evaluate",
            json!({"expression":expression,"returnByValue":true}),
            Some(session),
        )?;
        Ok(value["result"].get("value").cloned().unwrap_or(Value::Null))
    }
    pub(super) fn evaluate(&mut self, expression: &str) -> Result<Value> {
        let session = self.session.clone();
        self.evaluate_session(expression, &session)
    }
    pub(super) fn targets(&mut self) -> Result<Vec<Value>> {
        Ok(
            self.cdp("Target.getTargets", json!({}), None)?["targetInfos"]
                .as_array()
                .ok_or("target list")?
                .clone(),
        )
    }
    pub(super) fn tree(&self) -> Result<Value> {
        self.swaymsg(&["-r", "-t", "get_tree"])
    }
    pub(super) fn nodes(node: &Value, result: &mut Vec<Value>) {
        result.push(node.clone());
        for key in ["nodes", "floating_nodes"] {
            if let Some(children) = node[key].as_array() {
                for child in children {
                    Self::nodes(child, result);
                }
            }
        }
    }
    pub(super) fn windows(&self) -> Result<Vec<Value>> {
        let mut nodes = Vec::new();
        Self::nodes(&self.tree()?, &mut nodes);
        Ok(nodes
            .into_iter()
            .filter(|node| {
                !node["pid"].is_null() && (!node["app_id"].is_null() || !node["window"].is_null())
            })
            .collect())
    }
    pub(super) fn current_main(&self) -> Result<Value> {
        self.windows()?
            .into_iter()
            .find(|node| node["id"] == self.main["id"] && node["pid"] == self.main["pid"])
            .ok_or_else(|| fail("Main browser window vanished"))
    }
    pub(super) fn focus_main(&self) -> Result<()> {
        let id = as_i64(&self.main, "id")?;
        let reply = self.swaymsg(&["-r", &format!("[con_id={id}] focus")])?;
        ensure(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            "Main focus failed",
        )
    }
    pub(super) fn key(&mut self, values: &[&str]) -> Result<()> {
        if self.keyboard_route_active {
            writeln!(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.out.join("keyboard-save-input.jsonl"))?,
                "{}",
                json!({"keys":values})
            )?;
        }
        self.keyboard.as_mut().ok_or("keyboard")?.key(values)
    }
    pub(super) fn navigate(&mut self, url: &str) -> Result<()> {
        if self.keyboard_route_active {
            ensure(
                self.current_main()?["focused"] == true,
                "Keyboard-only navigation lost captured main window focus",
            )?;
        } else {
            self.focus_main()?;
        }
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&[url])?;
        self.key(&["-k", "Return"])
    }
    pub(super) fn click_page(&mut self, selector: &str) -> Result<()> {
        self.click_expression(
            &format!(
                "document.querySelector({})",
                serde_json::to_string(selector)?
            ),
            None,
            None,
        )
    }
    pub(super) fn wait_eval(
        &mut self,
        expression: &str,
        expected: Value,
        label: &str,
    ) -> Result<()> {
        wait(label, Duration::from_secs(15), || {
            Ok((self.evaluate(expression)? == expected).then_some(()))
        })
    }
    pub(super) fn wait_window(
        &self,
        predicate: impl Fn(&Value) -> bool,
        label: &str,
    ) -> Result<Value> {
        wait(label, Duration::from_secs(15), || {
            Ok(self.windows()?.into_iter().find(|node| predicate(node)))
        })
    }
}
