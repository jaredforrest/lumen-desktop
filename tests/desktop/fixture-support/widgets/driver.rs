use super::*;

#[path = "../controls/interaction.rs"]
mod interaction;
#[path = "../controls/files_audit.rs"]
mod files_audit;
#[path = "../controls/wait.rs"]
mod wait;

pub(super) struct Driver {
    pub(super) opt: Options,
    pub(super) vars: BTreeMap<String, String>,
    pub(super) runtime: PathBuf,
    pub(super) out: PathBuf,
    pub(super) qml: PathBuf,
    pub(super) processes: Vec<Managed>,
    pub(super) pointer: Option<Managed>,
}

impl Driver {
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.call("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self) -> Result<Value> {
        find_node(&self.tree()?, &|node| {
            node["app_id"] == "org.quickshell" && node["name"] == WINDOW_TITLE
        })
        .cloned()
        .ok_or_else(|| fail(format!("{CONTROL_LABEL} window unavailable")))
    }
    pub(super) fn point(&self, name: &str, rx: f64, ry: f64) -> Result<(f64, f64)> {
        let geometry = self.ipc_json("geometry", &[name])?;
        require(
            !geometry.is_null(),
            format!("{CONTROL_LABEL} control absent: {name}"),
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
}
