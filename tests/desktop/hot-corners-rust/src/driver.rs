use super::*;
impl Driver<'_> {
    fn send(&mut self, command: &str) -> Result<()> {
        let stream = self
            .pointer
            .stdin
            .as_mut()
            .ok_or("Pointer stdin unavailable")?;
        stream.write_all(command.as_bytes())?;
        stream.write_all(b"\n")?;
        stream.flush()?;
        Ok(())
    }
    pub(super) fn motion(&mut self, x: f64, y: f64) -> Result<()> {
        self.send(&format!("m {x} {y}"))?;
        self.subscriber.collect(Duration::from_millis(150))
    }
    pub(super) fn button(&mut self, value: &str) -> Result<()> {
        self.send(value)?;
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
    pub(super) fn warp(&mut self, x: f64, y: f64) -> Result<()> {
        ipc(&format!("seat seat0 cursor set {x} {y}"), self.envs)?;
        self.subscriber.collect(Duration::from_millis(150))
    }
    pub(super) fn enter(
        &mut self,
        x: f64,
        y: f64,
        corner: Option<&str>,
        expected: &[(&str, Value)],
    ) -> Result<()> {
        let before = self.subscriber.events.len();
        self.warp(x + 0.25, y + 0.25)?;
        require(
            self.subscriber.events.len() == before,
            "Warp activated a corner",
        )?;
        self.motion(-0.25, -0.25)?;
        require(
            self.subscriber.events.len() == before + 1,
            "Pointer entry did not produce exactly one corner event",
        )?;
        let event = self.subscriber.latest()?;
        require(
            event["corner"] == json!(corner),
            &format!("Wrong corner event: {event}"),
        )?;
        for (key, value) in expected {
            require(
                event[*key] == *value,
                &format!("Wrong {key} in corner event: {event}"),
            )?;
        }
        Ok(())
    }
}
