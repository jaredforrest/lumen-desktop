use super::*;
impl Driver {
    pub(super) fn motion(&mut self) -> Result<()> {
        self.ipc("preview", &[])?;
        self.wait_for("preview before motion", || {
            Ok(self.state()?["showing"] == true)
        })?;
        pause(300);
        self.move_to(200., 200.)?;
        self.command("m 5 5")?;
        self.wait_for("pointer motion dismissal", || {
            Ok(self.state()?["showing"] == false)
        })?;
        Ok(())
    }
    pub(super) fn inhibit(&mut self) -> Result<()> {
        self.ipc("inhibit", &["true"])?;
        self.ipc("preference", &["idleSeconds", "15"])?;
        self.wait_for("idle preference", || {
            Ok(self.state()?["preferences"]["idleSeconds"] == 15 && self.state()?["ready"] == true)
        })?;
        self.ipc("preference", &["enabled", "true"])?;
        self.wait_for("automatic saver preference", || {
            Ok(self.state()?["preferences"]["enabled"] == true && self.state()?["ready"] == true)
        })?;
        pause(16_000);
        require(
            self.state()?["showing"] == false,
            "Inhibited saver started automatically",
        )?;
        Ok(())
    }
    pub(super) fn idle(&mut self) -> Result<()> {
        self.ipc("inhibit", &["false"])?;
        self.wait_for("idle activation after inhibitor", || {
            Ok(self.state()?["showing"] == true)
        })?;
        self.key(&["-k", "Escape"])?;
        self.wait_for("idle saver dismissed", || {
            Ok(self.state()?["showing"] == false)
        })?;
        self.ipc("preference", &["enabled", "false"])?;
        self.wait_for("automatic saver disabled", || {
            Ok(self.state()?["preferences"]["enabled"] == false && self.state()?["ready"] == true)
        })?;
        Ok(())
    }
}
