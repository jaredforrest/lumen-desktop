use super::*;
fn nodes<'a>(node: &'a Value, output: &mut Vec<&'a Value>) {
    output.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, output);
            }
        }
    }
}
impl Audit<'_> {
    pub(super) fn ipc(&self, method: &str, arg: Option<&str>) -> Result<String> {
        let mut args = vec![
            "-p",
            self.fixture.to_str().ok_or("Non UTF-8 fixture")?,
            "ipc",
            "call",
            "surfaceAudit",
            method,
        ];
        if let Some(arg) = arg {
            args.push(arg);
        }
        call("quickshell", &args, self.env)
    }
    pub(super) fn collect(&self) -> Result<Vec<Value>> {
        wait("surface audit IPC", || {
            Ok((self.ipc("ready", None)? == "true").then_some(()))
        })?;
        let mut results = Vec::new();
        for (name, title) in [
            ("help", "Desktop Help"),
            ("session", "Session Options"),
            ("remote", "Remote Desktop"),
            ("overview", "Window Overview"),
            ("text", "Text Tools"),
            ("info", "File Info"),
            ("quick", "Quick Look"),
        ] {
            self.ipc("open", Some(name))?;
            results.push(wait(&format!("painted {name}"), || {
                self.window(name, title)
            })?);
        }
        for name in [
            "Desktop",
            "Application",
            "Controls",
            "Wi-Fi",
            "Bluetooth",
            "VPN",
            "Sound",
            "Focus",
            "Date",
            "Now Playing",
            "Launcher",
        ] {
            self.ipc("open", Some(name))?;
            results.push(wait(&format!("painted popup {name}"), || self.popup(name))?);
        }
        for name in [
            "forcequit",
            "folder",
            "switcher",
            "layout",
            "hud",
            "banner",
            "focus-editor",
        ] {
            self.ipc("open", Some(name))?;
            results.push(wait(&format!("painted overlay {name}"), || {
                self.overlay(name)
            })?);
        }
        Ok(results)
    }
    fn window(&self, name: &str, title: &str) -> Result<Option<Value>> {
        let env = self.env;
        let options = self.options;
        let tree: Value = serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], env)?)?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        let window = match all
            .into_iter()
            .find(|n| n["app_id"] == "org.quickshell" && n["name"] == title && n["visible"] == true)
        {
            Some(v) => v,
            None => return Ok(None),
        };
        if options.native_frame == "on" && window["deco_rect"]["height"].as_i64().unwrap_or(0) <= 0
        {
            let response: Value = serde_json::from_str(&call(
                "swaymsg",
                &[
                    &format!("[con_id={}]", window["id"]),
                    "border",
                    "normal",
                    "1",
                ],
                env,
            )?)?;
            require(
                response
                    .as_array()
                    .is_some_and(|v| v.iter().all(|row| row["success"] == true)),
                format!("Sway border failed: {response}"),
            )?;
            return Ok(None);
        }
        self.content(window, name)
    }
    fn content(&self, window: &Value, name: &str) -> Result<Option<Value>> {
        let out = self.out;
        let image = screenshot(out, &format!("{name}.png"), self.env)?;
        let rect = &window["rect"];
        let crop = image.crop(
            number(rect, "x")? + 15,
            number(rect, "y")? + 55,
            number(rect, "x")? + number(rect, "width")? - 15,
            number(rect, "y")? + number(rect, "height")? - 15,
        );
        let (mean, deviation) = crop.stats();
        if !useful(&mean, &deviation) {
            return Ok(None);
        };
        crop.save(&out.join(format!("{name}-content.png")))?;
        Ok(Some(
            json!({"surface":name,"mean":mean,"deviation":deviation,"rect":rect,"decoration":window["deco_rect"]}),
        ))
    }
}
