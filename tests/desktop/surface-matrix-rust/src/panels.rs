use super::*;
impl Audit<'_> {
    pub(super) fn popup(&self, name: &str) -> Result<Option<Value>> {
        let fixture = self.fixture;
        let data: Value = serde_json::from_str(&call(
            "quickshell",
            &[
                "-p",
                fixture.to_str().unwrap(),
                "ipc",
                "call",
                "desktop",
                "layout",
            ],
            self.env,
        )?)?;
        let panel = match data.as_array().and_then(|rows| {
            rows.iter()
                .find(|row| row["menu"] == name && row["panelWidth"].as_f64().unwrap_or(0.0) > 0.0)
        }) {
            Some(v) => v,
            None => return Ok(None),
        };
        let shot = format!("popup-{}.png", name.replace(' ', "-"));
        let image = screenshot(self.out, &shot, self.env)?;
        let x = number(panel, "x")?;
        let y = number(panel, "y")?;
        let w = number(panel, "panelWidth")?;
        let h = number(panel, "panelHeight")?;
        let crop = image.crop(
            x + 10,
            y + 10,
            (x + w - 10).min(image.width as i64),
            (y + h - 10).min(image.height as i64),
        );
        let (mean, deviation) = crop.stats();
        if !useful(&mean, &deviation) {
            return Ok(None);
        };
        let header = if ["Controls", "Date", "Now Playing", "VPN"].contains(&name) {
            // Date paints separate cards inside the panel’s 12 px inset.
            let inset = if name == "Date" { 12 } else { 0 };
            let pixel = image.pixel(x + w / 2, y + inset + 5);
            if pixel.iter().max().copied().unwrap_or(0) <= 10 {
                return Ok(None);
            };
            Some(pixel)
        } else {
            None
        };
        Ok(Some(
            json!({"surface":name,"mean":mean,"deviation":deviation,"layout":panel,"headerMaterialPixel":header}),
        ))
    }
    pub(super) fn overlay(&self, name: &str) -> Result<Option<Value>> {
        let out = self.out;
        let mut rect = if name == "hud" {
            json!({"x":545,"y":634,"width":190,"height":146})
        } else if name == "banner" {
            json!({"x":916,"y":35,"width":350,"height":100})
        } else {
            serde_json::from_str::<Value>(&self.ipc("geometry", Some(name))?)?
        };
        if rect.is_null() {
            return Ok(None);
        }
        if name == "focus-editor" {
            rect["x"] = json!(968 + number(&rect, "x")?);
            rect["y"] = json!(38 + number(&rect, "y")?);
        }
        let image = screenshot(out, &format!("overlay-{name}.png"), self.env)?;
        let x = number(&rect, "x")?;
        let y = number(&rect, "y")?;
        let w = number(&rect, "width")?;
        let h = number(&rect, "height")?;
        let crop = image.crop(x + 12, y + 12, x + w - 12, y + h - 12);
        let (mean, deviation) = crop.stats();
        if !useful(&mean, &deviation) {
            return Ok(None);
        };
        crop.save(&out.join(format!("overlay-{name}-content.png")))?;
        Ok(Some(
            json!({"surface":name,"mean":mean,"deviation":deviation,"rect":rect}),
        ))
    }
}
