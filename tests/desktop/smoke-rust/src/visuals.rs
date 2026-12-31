use super::*;
impl Driver {
    pub(super) fn window_visual_capture(&self, observed: &Value) -> Result<()> {
        let log = File::create(self.run.join("window-visual-pointer.log"))?;
        let mut pointer = Managed(
            Command::new(env!("LUMEN_SMOKE_POINTER"))
                .args(["pointer", "move", "0", "0"])
                .env_clear()
                .envs(&self.vars)
                .stdin(Stdio::piped())
                .stdout(Stdio::from(log.try_clone()?))
                .stderr(Stdio::from(log))
                .process_group(0)
                .spawn()?,
        );
        let mut move_pointer = || -> Result<()> {
            let input = pointer
                .0
                .stdin
                .as_mut()
                .ok_or("Persistent pointer input missing")?;
            input.write_all(b"m 1 0\n")?;
            input.flush()?;
            thread::sleep(Duration::from_millis(100));
            Ok(())
        };
        move_pointer()?;
        let node = self.focus_visual(observed)?;
        let node = &node;
        self.compare_corners(node)?;
        self.layout_menu(node, &mut move_pointer)?;
        let samples = self.hover_samples(&mut move_pointer)?;
        let id = &observed["id"];
        if self.opt.verify_window_hover {
            self.keyboard_hover(&samples)?;
            self.activate_hover(node, id, &mut move_pointer)?;
        } else {
            self.key(&["-k", "Escape"])?;
        }
        save_json(
            &self.run.join("window-visuals.json"),
            &json!({"purpose":"Repeatable issue evidence; corner quality remains a visual check",
                    "hoverVerified":self.opt.verify_window_hover,"hardwareRendererRequested":self.opt.hardware_renderer,
                    "samples":samples,"scale":env::var("LUMEN_RELEASE_SCALE").unwrap_or("1".into()),
                    "applicationProfile":"disposable; no credentials"}),
        )
    }
    pub(super) fn focus_visual(&self, observed: &Value) -> Result<Value> {
        let id = &observed["id"];
        self.run_command(
            "swaymsg",
            &[&format!("[con_id={id}] border normal 1, focus")],
        )?;
        thread::sleep(Duration::from_millis(350));
        let tree = self.tree()?;
        let node = find_node(&tree, &|n| n["id"] == *id).ok_or("Visual specimen disappeared")?;
        save_json(&self.run.join("window-visual-specimen.json"), node)?;
        self.capture("window-corners.png")?;
        Ok(node.clone())
    }
    fn layout_menu(
        &self,
        node: &Value,
        move_pointer: &mut impl FnMut() -> Result<()>,
    ) -> Result<()> {
        let x = integer(&node["rect"], "x")? + 60;
        let y = integer(&node["rect"], "y")? - integer(&node["deco_rect"], "height")? + 16;
        self.run_command("swaymsg", &[&format!("seat seat0 cursor set {x} {y}")])?;
        move_pointer()?;
        self.wait_for("Native green-button menu", || {
            Ok(self.ipc_json("windowLayoutStatus", &[])?["visible"] == true)
        })?;
        Ok(())
    }
    fn hover_samples(&self, move_pointer: &mut impl FnMut() -> Result<()>) -> Result<Vec<Value>> {
        let mut samples = Vec::new();
        for index in [1usize, 6usize] {
            let before = self.ipc_json("windowLayoutStatus", &[])?;
            let row = &before["rows"][index];
            let x = number(row, "x")? + number(row, "width")? / 2.;
            let y = number(row, "y")? + number(row, "height")? / 2.;
            self.run_command("swaymsg", &[&format!("seat seat0 cursor set {x} {y}")])?;
            move_pointer()?;
            thread::sleep(Duration::from_millis(350));
            let state = self.ipc_json("windowLayoutStatus", &[])?;
            require(
                state["visible"] == true,
                "Layout menu closed before capture",
            )?;
            let filename = format!("window-menu-hover-{index}.png");
            self.run_command(
                "grim",
                &[
                    "-c",
                    self.run.join(&filename).to_str().ok_or("Capture path")?,
                ],
            )?;
            samples.push(json!({"pointerRow":index,"pointer":{"x":x+1.,"y":y},
                        "highlightFollowsPointer":state["selected"].as_u64()==Some(index as u64),"state":state,
                        "image":filename}));
        }
        Ok(samples)
    }
    fn keyboard_hover(&self, samples: &[Value]) -> Result<()> {
        require(
            samples
                .iter()
                .all(|row| row["highlightFollowsPointer"] == true),
            "Menu highlight did not follow actual pointer rows",
        )?;
        self.key(&["-k", "Up"])?;
        self.wait_for("Keyboard Up after pointer", || {
            Ok(self.ipc_json("windowLayoutStatus", &[])?["selected"] == 5)
        })?;
        self.key(&["-k", "Down"])?;
        self.wait_for("Keyboard Down after pointer", || {
            Ok(self.ipc_json("windowLayoutStatus", &[])?["selected"] == 6)
        })?;
        Ok(())
    }
    fn activate_hover(
        &self,
        node: &Value,
        id: &Value,
        move_pointer: &mut impl FnMut() -> Result<()>,
    ) -> Result<()> {
        self.return_to_fill(move_pointer)?;
        self.key(&["-k", "Return"])?;
        self.wait_for("Hovered layout activates the captured window", || {
            let tree = self.tree()?;
            let Some(after) = find_node(&tree, &|n| n["id"] == *id) else {
                return Ok(false);
            };
            Ok(after["fullscreen_mode"] == 0
                && integer(&after["rect"], "width")? > integer(&node["rect"], "width")?)
        })?;
        self.capture("window-menu-activated.png")?;
        Ok(())
    }
    fn return_to_fill(&self, move_pointer: &mut impl FnMut() -> Result<()>) -> Result<()> {
        let state = self.ipc_json("windowLayoutStatus", &[])?;
        let row = &state["rows"][1];
        let x = number(row, "x")? + number(row, "width")? / 2.;
        let y = number(row, "y")? + number(row, "height")? / 2.;
        self.run_command("swaymsg", &[&format!("seat seat0 cursor set {x} {y}")])?;
        move_pointer()?;
        self.wait_for("Pointer returns to Fill after keyboard navigation", || {
            Ok(self.ipc_json("windowLayoutStatus", &[])?["selected"] == 1)
        })?;
        Ok(())
    }
}
