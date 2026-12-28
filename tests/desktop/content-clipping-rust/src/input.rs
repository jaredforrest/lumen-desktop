use super::*;
impl Fixture {
    pub(super) fn search(
        &mut self,
        status: &Value,
        box_rect: &Value,
        client: &Value,
    ) -> Result<()> {
        self.click_search(&status, &box_rect, &client)?;
        wait("search focus", || {
            Ok((self.state()?["searchFocused"] == true).then_some(()))
        })?;
        self.call("wtype", &["-M", "ctrl", "-k", "a", "-m", "ctrl", "edge"])?;
        wait("search typing", || {
            Ok((self.state()?["query"] == "edge").then_some(()))
        })?;
        self.call(
            "wtype",
            &["-M", "ctrl", "-k", "a", "-m", "ctrl", "-k", "BackSpace"],
        )?;
        wait("search clearing", || {
            Ok((self.state()?["query"] == "").then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn scroll(
        &mut self,
        origin_x: f64,
        origin_y: f64,
        record: &mut Value,
    ) -> Result<()> {
        self.shell("resetViewport", &[])?;
        let viewport = self.state()?["viewport"].clone();
        let scroll_needed =
            number(&viewport["contentHeight"])? > number(&viewport["rect"]["height"])?;
        let target_x = number(&viewport["rect"]["x"])? + 10.0;
        let target_y = number(&viewport["rect"]["y"])? + number(&viewport["rect"]["height"])? / 2.0;
        self.ipc(&format!(
            "seat seat0 cursor set {} {}",
            (origin_x + target_x).round_ties_even() as i64,
            (origin_y + target_y).round_ties_even() as i64
        ))?;
        self.pointer_command("m 0 0\n")?;
        self.hover(&viewport)?;
        self.verify_scroll(scroll_needed)?;
        record["productionScrollInput"] =
            json!({"overflow":scroll_needed,"before":viewport,"after":self.state()?["viewport"]});
        Ok(())
    }
    fn click_search(&mut self, status: &Value, box_rect: &Value, client: &Value) -> Result<()> {
        let target = &status["search"];
        require(!target.is_null(), "Search field unavailable")?;
        self.click(
            number(&box_rect["x"])?
                + number(&client["x"])?
                + number(&target["x"])?
                + number(&target["width"])? / 2.0,
            number(&box_rect["y"])?
                + number(&client["y"])?
                + number(&target["y"])?
                + number(&target["height"])? / 2.0,
        )?;
        Ok(())
    }
    fn hover(&self, viewport: &Value) -> Result<()> {
        wait("viewport hover", || {
            let state = self.state()?;
            let v = &state["viewport"];
            Ok((v["hovered"] == true
                && (number(&v["pointerX"])? - 10.0).abs() <= 1.0
                && (number(&v["pointerY"])? - number(&viewport["rect"]["height"])? / 2.0).abs()
                    <= 1.0)
                .then_some(()))
        })?;
        Ok(())
    }
}
impl Fixture {
    fn verify_scroll(&mut self, scroll_needed: bool) -> Result<()> {
        self.pointer_command("w 1\n")?;
        if scroll_needed {
            wait("viewport scroll", || {
                Ok((number(&self.state()?["viewport"]["y"])? > 0.0).then_some(()))
            })?;
        } else {
            require(
                number(&self.state()?["viewport"]["y"])? == 0.0,
                "Viewport scrolled without overflow",
            )?;
        }
        Ok(())
    }
}
