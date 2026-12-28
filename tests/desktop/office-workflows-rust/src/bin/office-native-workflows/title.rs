use super::*;
impl Native {
    pub(in super::super) fn type_title(&mut self, marker: &str) -> Result<()> {
        let slide = self.tool("inspect_slide", Some(json!({"index":0})))?;
        let ui = self.app_ui()?;
        let info = self.control_command("document.inspect")?;
        let title = slide["shapes"]
            .as_array()
            .ok_or("Slide shapes missing")?
            .iter()
            .filter(|shape| {
                ["title", "ctrTitle"].contains(&shape["placeholder"].as_str().unwrap_or(""))
            })
            .collect::<Vec<_>>();
        ensure(title.len() == 1, "New slide title placeholder missing")?;
        let b = title[0]["box"].as_array().ok_or("Title box missing")?;
        let r = ui["slideRect"].as_array().ok_or("Slide rect missing")?;
        let owner = self.native()?.ok_or("Native window missing")?;
        let (x, y, scale) = target(&owner, r, b, &info)?;
        self.set_fact(
            "newPresentationTitleTarget",
            json!({"shape":title[0],"point":[x,y],"slideRect":r,"scale":scale}),
        );
        self.pointer_events(x, y, &["p", "r", "p", "r"])?;
        self.key(&["-k", "End"])?;
        self.key(&["--", marker])?;
        Ok(())
    }
}
fn target(owner: &Value, r: &[Value], b: &[Value], info: &Value) -> Result<(f64, f64, f64)> {
    let scale = number(&r[2])? / number(&info["slideSize"][0])?;
    let x = number(&owner["rect"]["x"])?
        + number(&r[0])?
        + (number(&b[0])? + number(&b[2])? / 2.0) * scale;
    let y = number(&owner["rect"]["y"])?
        + number(&r[1])?
        + (number(&b[1])? + number(&b[3])? / 2.0) * scale;
    Ok((x, y, scale))
}
