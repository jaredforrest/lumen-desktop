use super::*;

impl Fixture {
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        log: &str,
        interactive: bool,
    ) -> Result<usize> {
        self.children
            .launch(program, args, &self.env, &self.out.join(log), interactive)
    }
    pub(super) fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        call(program, args, &self.env)
    }
    pub(super) fn ipc(&self, command: &str) -> Result<()> {
        let reply: Value = serde_json::from_str(&self.call("swaymsg", &[command])?)?;
        ensure(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|r| r["success"] == true)),
            format!("Sway rejected {command}: {reply}"),
        )?;
        nap(200);
        Ok(())
    }
    pub(super) fn tree(&self) -> Result<Value> {
        serde_json::from_str(&self.call("swaymsg", &["-t", "get_tree", "-r"])?).map_err(Into::into)
    }
    pub(super) fn leaves(&self) -> Result<Vec<Value>> {
        let mut all = Vec::new();
        descendants(&self.tree()?, &mut all);
        Ok(all)
    }
    pub(super) fn named(&self, name: &str) -> Result<Value> {
        self.leaves()?
            .into_iter()
            .find(|n| n["name"] == name)
            .ok_or_else(|| fail(format!("Missing window {name}")))
    }
    pub(super) fn wait_named(&self, name: &str) -> Result<Value> {
        wait(name, || {
            Ok(self.leaves()?.into_iter().find(|n| n["name"] == name))
        })
    }
    pub(super) fn click(&self, x: i64, y: i64) -> Result<()> {
        self.ipc(&format!("seat seat0 cursor set {x} {y}"))?;
        self.ipc("seat seat0 cursor press button1")?;
        self.ipc("seat seat0 cursor release button1")
    }
    pub(super) fn grim(&self, name: &str) -> Result<()> {
        self.call("grim", &[&s(&self.out.join(name))])?;
        Ok(())
    }
    pub(super) fn buttons(&self, name: &str, node: &Value, scale: i64) -> Result<()> {
        let r = &node["deco_rect"];
        let y = (number(r, "y")? + 16) * scale;
        let image = RgbImage::read(&self.out.join(name))?;
        let colors = (0..3)
            .map(|i| image.pixel((number(r, "x").unwrap_or(0) + 20 + i * 20) * scale, y))
            .collect::<Vec<_>>();
        ensure(
            colors == vec![[255, 95, 87], [254, 188, 46], [40, 200, 64]],
            format!("Unexpected native button colors: {colors:?}"),
        )
    }
    pub(super) fn menu_status(&self, fixture: &Path) -> Result<Value> {
        serde_json::from_str(&self.call(
            "quickshell",
            &["-p", &s(fixture), "ipc", "call", "fixture", "status"],
        )?)
        .map_err(Into::into)
    }
}
