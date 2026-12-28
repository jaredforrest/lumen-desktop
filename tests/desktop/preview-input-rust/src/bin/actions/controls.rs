use super::*;

impl Test {
    pub(super) fn focused_button(&mut self, surface: &str, text: &str) -> Result<(Value, Value)> {
        let b = wait(&format!("button {text}"), 12, || {
            let v = self.button(surface, text)?;
            Ok(v["title"].is_string().then_some(v))
        })?;
        let title = b["title"].as_str().ok_or("button owner title")?.to_owned();
        let owned = wait("mapped exact control owner", 12, || {
            Ok(node(&self.f.tree()?, self.shell, &title))
        })?;
        let id = owned["id"].as_i64().ok_or("control owner id")?;
        self.f
            .call("swaymsg", &["-r", &format!("[con_id={id}] focus")])?;
        let (n, b) = wait("focused configured exact control owner", 12, || {
            let n = node(&self.f.tree()?, self.shell, &title);
            let b = self.button(surface, text)?;
            Ok(n.filter(|v| {
                v["id"] == id
                    && v["focused"] == true
                    && b["active"] == true
                    && v["window_rect"]["width"] == b["windowWidth"]
                    && v["window_rect"]["height"] == b["windowHeight"]
            })
            .map(|v| (v, b)))
        })?;
        Ok((n, b))
    }
}

impl Test {
    pub(super) fn ipc(&self, method: &str, args: &[&str]) -> Result<String> {
        let mut cmd = vec![
            "-p",
            self.qml.to_str().ok_or("QML path")?,
            "ipc",
            "call",
            "fixture",
            method,
        ];
        cmd.extend(args);
        self.f.call("quickshell", &cmd)
    }
    pub(super) fn state(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.ipc("status", &[])?)?)
    }
    pub(super) fn records(&self, name: &str) -> Result<Vec<Value>> {
        records(&self.f.out.join(name))
    }
    pub(super) fn button(&self, surface: &str, text: &str) -> Result<Value> {
        Ok(serde_json::from_str(
            &self.ipc("button", &[surface, text])?,
        )?)
    }
    pub(super) fn point(&mut self, surface: &str, text: &str) -> Result<Value> {
        let (n, b) = self.focused_button(surface, text)?;

        fs::write(
            self.f.out.join("point.json"),
            serde_json::to_vec_pretty(&json!({"position":b,"node":n}))?,
        )?;
        let x = round(
            n["rect"]["x"].as_f64().unwrap_or(0.)
                + n["window_rect"]["x"].as_f64().unwrap_or(0.)
                + b["x"].as_f64().ok_or("button x")?,
        );
        let y = round(
            n["rect"]["y"].as_f64().unwrap_or(0.)
                + n["window_rect"]["y"].as_f64().unwrap_or(0.)
                + b["y"].as_f64().ok_or("button y")?,
        );
        self.f.call(
            "swaymsg",
            &["-r", &format!("seat seat0 cursor set {x} {y}")],
        )?;
        self.f.write(self.pointer, "m 0.5 0.5\n")?;
        wait("hovered exact control", 12, || {
            Ok(self.button(surface, text)?["hovered"]
                .as_bool()
                .filter(|v| *v))
        })?;
        Ok(n)
    }
    pub(super) fn press(&mut self, surface: &str, text: &str) -> Result<()> {
        self.point(surface, text)?;
        self.f.write(self.pointer, "p\n")?;
        wait(&format!("actual pressed {text}"), 12, || {
            Ok(self.button(surface, text)?["down"].as_bool().filter(|v| *v))
        })?;
        Ok(())
    }
    pub(super) fn release(&mut self) -> Result<()> {
        self.f.write(self.pointer, "r\n")
    }
    pub(super) fn click(&mut self, surface: &str, text: &str) -> Result<()> {
        self.press(surface, text)?;
        self.release()
    }
    pub(super) fn menu(&mut self, text: &str) -> Result<()> {
        self.click("quick", "•••")?;
        self.click("quick", text)
    }
    pub(super) fn show(&self, path: &Path) -> Result<Value> {
        self.ipc("startPreview", &[&s(path)])?;
        wait("captured preview", 12, || {
            let st = self.state()?;
            Ok((st["result"]["sourcePath"] == s(path)
                && st["result"]["actionCapability"].as_str().is_some())
            .then_some(st))
        })
    }
    pub(super) fn key(&self, args: &[&str]) -> Result<()> {
        self.f.call("wtype", args)?;
        Ok(())
    }
    pub(super) fn check(&mut self, name: &'static str) {
        self.checks.push(name)
    }
}
