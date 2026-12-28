use super::*;

impl Driver {
    pub(super) fn players(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        self.first_player(session, checks)?;
        self.second_player(session)?;
        self.keyboard_play(session)?;
        self.paint(checks)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn choose(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
        control: &Proxy<'_>,
    ) -> Result<()> {
        let cold = self.cold(control)?;
        self.hydrate(control, &cold)?;
        let frozen_choices = self.open()?;
        self.replace(session, control, &frozen_choices)?;
        self.close(session, checks)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn transport(
        &mut self,
        session: &BusConnection,
        a11y: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        let before = self.held(session, checks)?;
        self.replacement(session, checks, before)?;
        let calls = self.keyboard_next(session)?;
        self.accessible_next(session, a11y, &calls)?;
        self.labels(a11y, checks)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn capabilities(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
    ) -> Result<()> {
        let before = self.hold_play(session)?;
        self.play(session, checks, before)?;
        let before = self.disable(session, checks)?;
        let calls = self.volume(session, before)?;
        self.seek(session, checks, &calls)?;
        Ok(())
    }
}

impl Driver {
    pub(super) fn replay(
        &mut self,
        session: &BusConnection,
        checks: &mut Vec<&'static str>,
        control: &Proxy<'_>,
    ) -> Result<()> {
        let frozen = self.freeze(control)?;
        self.release_identity(control, &frozen)?;
        self.restore(session, checks)?;
        self.reopen()?;
        self.verify_replay(checks)?;
        self.remove(session)?;
        self.unsupported(session)?;
        self.empty(session, checks)?;
        Ok(())
    }
}
