use super::*;

#[path = "../../fixture-support/controls/interaction.rs"]
mod interaction;
#[path = "../../fixture-support/controls/files_audit.rs"]
mod files_audit;
#[path = "../../fixture-support/controls/wait.rs"]
mod wait;

impl Driver {
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self) -> Result<Value> {
        find_node(&self.tree()?, &|node| {
            node["app_id"] == "org.quickshell" && node["name"] == "Calendar widget fixture"
        })
        .cloned()
        .ok_or_else(|| fail("Calendar widget window unavailable"))
    }
    pub(super) fn point(&self, name: &str, rx: f64, ry: f64) -> Result<(f64, f64)> {
        let geometry = self.ipc_json("geometry", &[name])?;
        require(
            !geometry.is_null(),
            format!("Calendar widget control absent: {name}"),
        )?;
        let window = self.window()?;
        let rect = &window["rect"];
        Ok((
            number(rect, "x")? + number(&geometry, "x")? + number(&geometry, "width")? * rx,
            number(rect, "y")?
                + number(&geometry, "y")?
                + number(&geometry, "height")?.min(25.) * ry,
        ))
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.call("wtype", args)?;
        pause(150);
        Ok(())
    }
    pub(super) fn focus_until(&self, name: &str) -> Result<()> {
        for _ in 0..12 {
            self.key(&["-k", "Tab"])?;
            if self.state()?["focus"] == name {
                return Ok(());
            }
        }
        Err(fail(format!(
            "Keyboard focus did not reach {name}: {}",
            self.state()?
        )))
    }
}
