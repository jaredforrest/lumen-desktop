use super::{Policy, Result, Value, json};
impl Policy {
    pub fn assign(&mut self, app: &str, kind: &str, target: Option<&str>) -> Result<()> {
        if !(app.starts_with("wayland:") || app.starts_with("x11:"))
            || app.split_once(':').is_none_or(|(_, name)| name.is_empty())
        {
            return Err("An exact typed application identity is required".into());
        }
        if !matches!(kind, "none" | "all" | "desktop" | "display")
            || matches!(kind, "none" | "all") != target.is_none()
            || target == Some("")
        {
            return Err("Invalid application assignment".into());
        }
        self.state["assignments"][app] = json!({"kind":kind,"target_id":target});
        self.save()
    }
    pub fn destination(&self, node: &Value) -> Value {
        let app = Self::application(node).unwrap_or_default();
        let assignment = self.state["assignments"][&app]
            .as_object()
            .map(|_| self.state["assignments"][&app].clone())
            .unwrap_or(json!({"kind":"none","target_id":null}));
        let kind = assignment["kind"].as_str().unwrap_or("none");
        let target = assignment["target_id"].as_str().unwrap_or("");
        if kind == "none" {
            return json!({"status":"unassigned"});
        }
        if kind == "all" {
            return json!({"status":"membership","scope":"current-display","assignment":assignment});
        }
        if kind == "desktop" {
            let item = &self.state["desktops"][target];
            if !item.is_null() {
                if self.current.values().any(|key| key == target) {
                    return json!({"status":"available","workspace":item["name"]});
                }
                if self.outputs.values().any(|name| item["output"] == *name) {
                    return json!({"status":"available","workspace":item["name"],"recreate_on_output":item["output"]});
                }
            }
        } else if kind == "display" {
            if let Some(visible) = self.visible(target) {
                return visible;
            }
        }
        json!({"status":"unavailable","reason":"Assignment target is unavailable","fallback":"keep-current-placement",
                "assignment":assignment})
    }
    fn visible(&self, target: &str) -> Option<Value> {
        let connector = self.outputs.get(target)?;
        let ws = self
            .workspaces
            .iter()
            .find(|ws| ws["output"] == *connector && ws["visible"] == true)?;
        Some(json!({"status":"available","workspace":ws["name"]}))
    }
    pub fn status(&self) -> Value {
        json!({"desktops":self.state["desktops"],"order":self.order(None),"assignments":self.state["assignments"],
                "auto_reorder":self.state["auto_reorder"],"displaySpaces":self.display_status,
                "capabilities":{"all_desktops":{"supported":true,"scope":"current-display",
                    "window_kind":"provider-dependent"}},"outputs":self.outputs})
    }
}
