use super::*;

impl Test {
    pub(super) fn focused_control(&mut self, name: &str) -> Result<(Value, Value)> {
        let b = wait(&format!("actual {name} control"), 12, || {
            let v = self.button(name)?;
            Ok(v["title"].is_string().then_some(v))
        })?;
        let title = b["title"].as_str().ok_or("control title")?.to_owned();
        let n = wait("exact markup control owner", 12, || {
            Ok(node(&self.f.tree()?, self.shell, &title))
        })?;
        let id = n["id"].as_i64().ok_or("control window id")?;
        self.f.ipc(&format!("[con_id={id}] focus"))?;
        let (n, b) = wait("focused markup owner", 12, || {
            let n = node(&self.f.tree()?, self.shell, &title);
            let b = self.button(name)?;
            Ok(
                n.filter(|v| v["id"] == id && v["focused"] == true && b["active"] == true)
                    .map(|v| (v, b)),
            )
        })?;
        Ok((n, b))
    }
}

impl Test {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut argv = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "fixture",
            method,
        ];
        argv.extend(args);
        self.f.call("quickshell", &argv)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("status", &[])?)?)
    }
    pub(super) fn button(&self, name: &str) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("button", &[name])?)?)
    }
    pub(super) fn move_to(&mut self, name: &str, dx: f64, dy: f64) -> Result<Value> {
        let (n, b) = self.focused_control(name)?;

        let x = round(
            n["rect"]["x"].as_f64().unwrap_or(0.)
                + n["window_rect"]["x"].as_f64().unwrap_or(0.)
                + b["x"].as_f64().ok_or("control x")?
                + dx,
        );
        let y = round(
            n["rect"]["y"].as_f64().unwrap_or(0.)
                + n["window_rect"]["y"].as_f64().unwrap_or(0.)
                + b["y"].as_f64().ok_or("control y")?
                + dy,
        );
        self.f.ipc(&format!("seat seat0 cursor set {x} {y}"))?;
        self.f.write(self.pointer, "m 0.5 0.5\n")?;
        if name != "markup-drawing-surface" {
            wait("hovered markup control", 12, || {
                Ok(self.button(name)?["hovered"].as_bool().filter(|v| *v))
            })?;
        }
        Ok(b)
    }
    pub(super) fn click(&mut self, name: &str) -> Result<()> {
        self.move_to(name, 0., 0.)?;
        self.f.write(self.pointer, "p\n")?;
        wait("pressed markup control", 12, || {
            Ok(self.button(name)?["down"].as_bool().filter(|v| *v))
        })?;
        self.f.write(self.pointer, "r\n")?;
        pause(120);
        Ok(())
    }
    pub(super) fn begin(&mut self) -> Result<()> {
        self.click("•••")?;
        wait("annotation command", 12, || {
            Ok(self.button("Annotate a Copy…")?["title"]
                .is_string()
                .then_some(()))
        })?;
        self.click("Annotate a Copy…")?;
        wait("markup popup", 12, || {
            Ok((self.state()?["markup"] == true).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn start(&self, path: &Path) -> Result<()> {
        wait("Quick Look IPC ready", 12, || {
            Ok(self.ipc("startPreview", &[&s(path)]).ok().map(|_| ()))
        })?;
        wait("image preview", 12, || {
            Ok((self.state()?["result"]["path"] == s(path)).then_some(()))
        })?;
        Ok(())
    }
    pub(super) fn draw_line(&mut self) -> Result<()> {
        self.move_to("markup-drawing-surface", -80., 0.)?;
        self.f.write(self.pointer, "p\n")?;
        wait("drawing press", 12, || {
            Ok((self.state()?["drawing"] == true).then_some(()))
        })?;
        self.f.write(self.pointer, "m 160 0\n")?;
        wait("freehand movement", 12, || {
            Ok((self.state()?["draft"]
                .as_array()
                .is_some_and(|v| v.len() > 2))
            .then_some(()))
        })?;
        self.f.write(self.pointer, "r\n")?;
        wait("freehand stroke", 12, || {
            Ok((self.state()?["strokes"]
                .as_array()
                .is_some_and(|v| v.len() == 1))
            .then_some(()))
        })?;
        Ok(())
    }
}
