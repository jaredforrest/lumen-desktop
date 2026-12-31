use super::*;
impl Fixture {
    pub(super) fn run(&mut self) -> Result<()> {
        let output = self.start()?;
        for mode in ["light", "dark"] {
            let current = self.open(&mode)?;
            let base_origin = self.file_origin(&current)?;
            let baseline = format!("{mode}-document-baseline.png");
            let under = self.capture(&baseline)?;
            self.phases(mode, base_origin, &output, &baseline, under)?;
            let distinct = current["regions"]
                .as_array()
                .ok_or("Regions absent")?
                .iter()
                .map(|r| color(&r["color"]))
                .collect::<Result<Vec<_>>>()?;
            ensure(
                distinct
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    >= 2,
                "Document and navigation roles collapsed",
            )?;
        }
        if self.opt.effects {
            let log = fs::read_to_string(self.opt.output.join("compositor.log"))?;
            ensure(
                [
                    "Creating scenefx FX renderer",
                    "GL renderer: llvmpipe",
                    "FX RENDERER: Shaders Initialized Successfully",
                    "Trying udmabuf allocator",
                    "Created GL FBO for buffer",
                ]
                .iter()
                .all(|s| log.contains(s)),
                "Effects renderer proof missing",
            )?;
        }
        save(
            &self.opt.output.join("result.json"),
            &json!({"passed":true,"sourceRevision":self.opt.revision,"cases":self.results,"isolation":"Private \
                user/PID/network/mount/IPC/UTS namespaces, detached host root, private buses and \
                document","notClaimed":["Reference-exact material measurements","All application interiors","Tooltip \
                hover interaction","Replacement of existing seven-surface live transparency/input corpus"]}),
        )?;
        Ok(())
    }
}
impl Fixture {
    fn open(&mut self, mode: &str) -> Result<Value> {
        self.theme(mode)?;
        self.ipc("open", &["base"])?;
        let current = wait("actual file document material regions", || {
            let state = self.state()?;
            Ok((state["ready"] == true
                && state["dark"] == (mode == "dark")
                && state["regions"].as_array().is_some_and(|v| v.len() == 3))
            .then_some(state))
        });
        let current = match current {
            Ok(v) => v,
            Err(e) => {
                let observed = self.state().unwrap_or(json!({"unavailable":true}));
                save(
                    &self.opt.output.join("failed-state.json"),
                    &json!({"state":observed,"tree":self.tree().unwrap_or(Value::Null)}),
                )?;
                return Err(e);
            }
        };
        Ok(current)
    }
}
impl Fixture {
    fn file_origin(&self, current: &Value) -> Result<Point> {
        let title = current["filesTitle"]
            .as_str()
            .ok_or("Files title missing")?;
        let window = wait("actual owned Files frame", || self.native(title))?;
        let base_origin = (
            n(&window["rect"], "x")? + n(&window["window_rect"], "x")?,
            n(&window["rect"], "y")? + n(&window["window_rect"], "y")?,
        );
        Ok(base_origin)
    }
}
impl Fixture {
    fn phases(
        &mut self,
        mode: &str,
        base_origin: Point,
        output: &Value,
        baseline: &str,
        mut under: Raster,
    ) -> Result<()> {
        for phase in ["base", "popover", "menu", "notification", "tooltip", "hud"] {
            self.ipc("open", &[phase])?;
            let current = wait(&format!("production {phase} maps"), || {
                let state = self.state()?;
                Ok(
                    (state["phase"] == phase && (phase == "base" || !state["overlay"].is_null()))
                        .then_some(state),
                )
            })?;
            let painted = wait(&format!("actual painted hierarchy {mode} {phase}"), || {
                self.paint(mode, phase, &under, base_origin, &output)
            })?;
            if phase == "base" {
                under = Raster::read(&self.opt.output.join(format!("{mode}-base.png")))?;
                under.save(&self.opt.output.join(&baseline))?;
            }
            self.results
                .push(json!({"mode":mode,"phase":phase,"state":current,"paint":painted}));
        }
        Ok(())
    }
}
