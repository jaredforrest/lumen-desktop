use super::*;
impl Driver {
    pub(super) fn tree(&self) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.run_command("swaymsg", &["-r", "-t", "get_tree"])?,
        )?)
    }
    pub(super) fn window(&self, name: &str) -> Result<Value> {
        let tree = self.tree()?;
        find_node(&tree, &|node| {
            node["app_id"] == "org.quickshell" && node["name"] == name
        })
        .cloned()
        .ok_or_else(|| fail(format!("Window {name} unavailable")))
    }
    pub(super) fn window_capture(&self, title: &str, filename: &str) -> Result<()> {
        self.review_window(title)?;
        self.wait_for(&format!("painted {title}"), || {
            let node = self.window(title)?;
            if !boolean(&node, "visible")?
                || (node["scratchpad_state"] != "none"
                    && !self.run.join("review-qhd.json").is_file())
            {
                return Ok(false);
            }
            self.painted(&node, filename)
        })
    }
    pub(super) fn screenshot_mean(&self, name: &str, rect: [usize; 4]) -> Result<f64> {
        let (means, _) = RgbImage::open(&self.run.join(name))?.moments(rect)?;
        Ok(means.iter().sum::<f64>() / 3.)
    }
    pub(super) fn save_failure(&self) {
        let mut value = serde_json::Map::new();
        for key in ["status", "filesStatus", "textToolsStatus", "layout"] {
            match self.ipc_json(key, &[]) {
                Ok(row) => {
                    value.insert(key.into(), row);
                }
                Err(error) => {
                    value.insert(format!("{key}Error"), json!(error.to_string()));
                }
            }
        }
        match self.tree() {
            Ok(tree) => {
                value.insert("tree".into(), tree);
            }
            Err(error) => {
                value.insert("treeError".into(), json!(error.to_string()));
            }
        }
        let _ = save_json(
            &self.run.join("readiness-failure.json"),
            &Value::Object(value),
        );
    }
}
impl Driver {
    fn painted(&self, node: &Value, filename: &str) -> Result<bool> {
        let rect = &node["rect"];
        self.capture(filename)?;
        let image = RgbImage::open(&self.run.join(filename))?;
        let x1 = (integer(rect, "x")? + 20).max(0) as usize;
        let y1 = (integer(rect, "y")? + 50).max(0) as usize;
        let x2 = (integer(rect, "x")? + integer(rect, "width")? - 20)
            .min(image.width as i64)
            .max(0) as usize;
        let y2 = (integer(rect, "y")? + integer(rect, "height")? - 20)
            .min(image.height as i64)
            .max(0) as usize;
        if x2 <= x1 || y2 <= y1 {
            return Ok(false);
        }
        let (mean, deviation) = image.moments([x1, y1, x2, y2])?;
        Ok(mean.iter().copied().fold(0., f64::max) > 10.
            && deviation.iter().copied().fold(0., f64::max) > 2.)
    }
}
