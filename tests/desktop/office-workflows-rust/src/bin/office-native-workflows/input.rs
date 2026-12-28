use super::*;
impl Native {
    pub(super) fn tool(&mut self, name: &str, args: Option<Value>) -> Result<Value> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .tool(name, args)
    }
    pub(super) fn control_command(&mut self, name: &str) -> Result<Value> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(&self.options.app, name, None)
    }
    pub(super) fn key(&mut self, args: &[&str]) -> Result<()> {
        let keyboard = self.keyboard.as_mut().ok_or("Keyboard unavailable")?;
        if let Some(index) = args.iter().position(|value| *value == "--") {
            for character in args.get(index + 1).ok_or("Text missing")?.chars() {
                keyboard.type_text(&character.to_string())?;
                thread::sleep(Duration::from_millis(40));
            }
            thread::sleep(Duration::from_millis(100));
            Ok(())
        } else {
            keyboard.key(args)
        }
    }
    pub(super) fn pointer_events(&mut self, x: f64, y: f64, events: &[&str]) -> Result<()> {
        self.command(
            "swaymsg",
            &[
                "seat",
                "seat0",
                "cursor",
                "set",
                &(x.round_ties_even() as i64).to_string(),
                &(y.round_ties_even() as i64).to_string(),
            ],
        )?;
        let index = self.pointer.ok_or("Pointer unavailable")?;
        for event in std::iter::once("m 0.5 0.5").chain(events.iter().copied()) {
            let stdin = self.processes[index]
                .0
                .stdin
                .as_mut()
                .ok_or("Pointer stdin")?;
            writeln!(stdin, "{event}")?;
            stdin.flush()?;
            thread::sleep(Duration::from_millis(120));
        }
        Ok(())
    }
    pub(super) fn screenshot(&self, name: &str) -> Result<()> {
        self.command("grim", &[self.out(name).to_str().ok_or("Screenshot path")?])?;
        Ok(())
    }
    pub(super) fn set_fact(&mut self, key: &str, value: Value) {
        self.facts[key] = value;
    }
    pub(super) fn inspect(&self) -> Result<Value> {
        match self.options.app.as_str() {
            "writer" => formats::writer(&self.source),
            "sheet" => formats::spreadsheet(&self.source),
            _ => formats::presentation(&self.source),
        }
    }
}
