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
impl Driver {
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        run_command(program, args, &self.vars)
    }
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut all = vec![
            "-p",
            self.qml.to_str().ok_or("QML path not UTF-8")?,
            "ipc",
            "call",
            "settingsAudit",
            method,
        ];
        all.extend(args);
        self.call("quickshell", &all)
    }
    pub(super) fn state(&self) -> Result<Value> {
        let value: Value = serde_json::from_str(&self.ipc("state", &[])?)?;
        save(&self.out.join("last-state.json"), &value)?;
        Ok(value)
    }
    pub(super) fn owner(&self) -> Result<Option<Value>> {
        let tree: Value = serde_json::from_str(&self.call("swaymsg", &["-r", "-t", "get_tree"])?)?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        let owners: Vec<_> = all
            .into_iter()
            .filter(|n| {
                n["pid"] == self.shell_pid
                    && n["app_id"] == "org.quickshell"
                    && n["name"] == "System Settings"
                    && n["window_rect"]["width"].as_i64().unwrap_or(0) > 0
                    && n["window_rect"]["height"].as_i64().unwrap_or(0) > 0
            })
            .collect();
        Ok(if owners.len() == 1 {
            Some(owners[0].clone())
        } else {
            None
        })
    }
    pub(super) fn focused(&self) -> Result<bool> {
        Ok(self.owner()?.as_ref().is_some_and(|n| n["focused"] == true))
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn chord(&self, key: &str, modifier: &str) -> Result<()> {
        self.key(&["-M", modifier, "-k", key, "-m", modifier])
    }
    pub(super) fn query(&self, text: &str) -> Result<()> {
        self.chord("f", "ctrl")?;
        wait("physical Ctrl+F search focus", || {
            Ok(self.state()?["searchGeometry"]["focus"]
                .as_bool()
                .filter(|v| *v))
        })?;
        self.chord("a", "ctrl")?;
        self.key(&[text])?;
        wait("actual typed query", || {
            Ok((self.state()?["search"] == text).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn point_result(&self, pointer: &mut Managed, con_id: i64) -> Result<()> {
        let (owner, _) = wait("exact client configure/focus", || {
            let Some(owner) = self.owner()? else {
                return Ok(None);
            };
            let state = self.state()?;
            Ok((owner["id"] == con_id
                && owner["focused"] == true
                && owner["window_rect"]["width"] == state["windowWidth"]
                && owner["window_rect"]["height"] == state["windowHeight"])
                .then_some((owner, state)))
        })?;
        let rect: Value = serde_json::from_str(&self.ipc("result", &["dock-size"])?)?;
        ensure(
            rect["w"].as_f64().unwrap_or(0.) > 0. && rect["h"].as_f64().unwrap_or(0.) > 0.,
            "Dock result geometry invalid",
        )?;
        let number = |v: &Value| v.as_f64().unwrap_or(0.);
        let x = (number(&owner["rect"]["x"])
            + number(&owner["window_rect"]["x"])
            + number(&rect["x"])
            + number(&rect["w"]) / 2.)
            .round();
        let y = (number(&owner["rect"]["y"])
            + number(&owner["window_rect"]["y"])
            + number(&rect["y"])
            + number(&rect["h"]) / 2.)
            .round();
        self.call(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &format!("{x:.0}"),
                &format!("{y:.0}"),
            ],
        )?;
        pointer.write("m 0.5 0.5\n")?;
        wait("physical result hover", || {
            let rect: Value = serde_json::from_str(&self.ipc("result", &["dock-size"])?)?;
            Ok((rect["hovered"] == true).then_some(()))
        })?;
        Ok(())
    }
}
