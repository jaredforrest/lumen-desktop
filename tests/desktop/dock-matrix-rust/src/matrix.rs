use super::*;

pub(super) struct Dock<'a> {
    pub(super) values: &'a BTreeMap<String, String>,
    pub(super) output: &'a Path,
    pub(super) fixture: &'a Path,
    pub(super) qs: &'a Path,
    pub(super) swaymsg: &'a Path,
    pub(super) grim: &'a Path,
    pub(super) children: &'a mut Children,
    pub(super) pointer_index: usize,
}
impl Dock<'_> {
    fn dimensions(&mut self, position: &str, geometry: &mut Vec<Value>) -> Result<()> {
        for size in [32, 48, 72] {
            ipc(
                self.qs,
                self.fixture,
                self.values,
                "configure",
                &[position, "false", &size.to_string()],
            )?;
            let state = wait("Dock geometry", || {
                let state = status(self.qs, self.fixture, self.values)?;
                Ok((state["position"] == position
                    && (number(&state, "iconSize")? - f64::from(size)).abs() < 1.0)
                    .then_some(state))
            })?;
            let vertical = state["vertical"]
                .as_bool()
                .ok_or("Dock orientation missing")?;
            require(
                (number(&state, "height")? > number(&state, "width")?) == vertical,
                format!("Dock orientation mismatch: {state}"),
            )?;
            require(
                number(&state, "zone")? >= f64::from(size + 26),
                format!("Dock exclusion zone too small: {state}"),
            )?;
            geometry.push(state);
        }
        Ok(())
    }
    fn hidden(&mut self, position: &str) -> Result<()> {
        ipc(
            self.qs,
            self.fixture,
            self.values,
            "configure",
            &[position, "true", "48"],
        )?;
        move_pointer(
            self.swaymsg,
            &mut self.children.0[self.pointer_index],
            self.values,
            500,
            350,
        )?;
        let hidden = wait("hidden Dock", || {
            let state = status(self.qs, self.fixture, self.values)?;
            Ok((state["revealed"] == false).then_some(state))
        })?;
        require(
            number(&hidden, "zone")? == 0.0,
            format!("Hidden Dock reserved space: {hidden}"),
        )?;
        Ok(())
    }
    fn reveal(&mut self, position: &str) -> Result<()> {
        let edge = match position {
            "bottom" => (500, 699),
            "left" => (0, 350),
            _ => (999, 350),
        };
        move_pointer(
            self.swaymsg,
            &mut self.children.0[self.pointer_index],
            self.values,
            edge.0,
            edge.1,
        )?;
        wait("revealed Dock", || {
            let state = status(self.qs, self.fixture, self.values)?;
            Ok((state["revealed"] == true).then_some(()))
        })?;
        Ok(())
    }
    fn hover(&mut self, position: &str) -> Result<()> {
        let interior = match position {
            "bottom" => (500, 663),
            "left" => (37, 350),
            _ => (963, 350),
        };
        move_pointer(
            self.swaymsg,
            &mut self.children.0[self.pointer_index],
            self.values,
            interior.0,
            interior.1,
        )?;
        let shown = wait("hovered Dock", || {
            let state = status(self.qs, self.fixture, self.values)?;
            Ok((number(&state, "hovered")? >= 0.0).then_some(state))
        })?;
        require(
            number(&shown, "activated")? == 0.0,
            format!("Pointer entered an app: {shown}"),
        )?;
        Ok(())
    }
    fn rehide(&mut self, position: &str) -> Result<()> {
        call(
            self.grim,
            &[self
                .output
                .join(format!("{position}.png"))
                .to_str()
                .ok_or("Image path invalid")?],
            self.values,
        )?;
        move_pointer(
            self.swaymsg,
            &mut self.children.0[self.pointer_index],
            self.values,
            500,
            350,
        )?;
        wait("Dock re-hidden", || {
            let state = status(self.qs, self.fixture, self.values)?;
            Ok((state["revealed"] == false).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn check_positions(&mut self, geometry: &mut Vec<Value>) -> Result<()> {
        for position in ["bottom", "left", "right"] {
            self.dimensions(position, geometry)?;
            self.hidden(position)?;
            self.reveal(position)?;
            self.hover(position)?;
            self.rehide(position)?;
        }
        Ok(())
    }
}
