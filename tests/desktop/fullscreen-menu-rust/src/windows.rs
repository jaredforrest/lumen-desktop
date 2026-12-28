use super::*;

impl Fixture {
    pub(super) fn id(&self) -> Result<i64> {
        self.native()?["id"]
            .as_i64()
            .ok_or_else(|| fail("Missing client id"))
    }
    pub(super) fn focus(&self, id: i64) -> Result<()> {
        self.call("swaymsg", &[&format!("[con_id={id}]"), "focus"])?;
        self.call(
            "quickshell",
            &[
                "-p",
                self.client.to_str().ok_or("Client path")?,
                "ipc",
                "call",
                "client",
                "focus",
            ],
        )?;
        Ok(())
    }
    pub(super) fn fullscreen(&self, id: i64, args: &[&str]) -> Result<()> {
        let mut argv = vec![format!("[con_id={id}]"), "fullscreen".into()];
        argv.extend(args.iter().map(|arg| arg.to_string()));
        self.call(
            "swaymsg",
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
        Ok(())
    }
}
