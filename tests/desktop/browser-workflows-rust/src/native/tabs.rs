use super::*;

impl Native {
    pub(super) fn basic(&mut self) -> Result<()> {
        self.tab_lifecycle()?;
        self.page_zoom()?;
        self.browser_fullscreen()?;
        self.finish_result()
    }
    pub(super) fn tab_lifecycle(&mut self) -> Result<()> {
        let initial = self
            .targets()?
            .into_iter()
            .filter(|target| target["type"] == "page")
            .map(|target| target["targetId"].clone())
            .collect::<HashSet<_>>();
        self.key(&["-M", "ctrl", "-k", "t", "-m", "ctrl"])?;
        let new = wait("actual new tab", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .into_iter()
                .find(|target| target["type"] == "page" && !initial.contains(&target["targetId"])))
        })?;
        let page = format!("{}/page", self.server.as_ref().ok_or("server")?.origin());
        self.key(&[&page])?;
        self.key(&["-k", "Return"])?;
        wait("native new-tab navigation", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .iter()
                .any(|target| target["targetId"] == new["targetId"] && target["url"] == page)
                .then_some(()))
        })?;
        self.close_test_tab(&new)?;
        self.reopen_test_tab(&initial, &new, &page)
    }
    pub(super) fn close_test_tab(&mut self, new: &Value) -> Result<()> {
        self.key(&["-M", "ctrl", "-k", "w", "-m", "ctrl"])?;
        wait("close captured tab", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .iter()
                .all(|target| target["targetId"] != new["targetId"])
                .then_some(()))
        })?;
        ensure(
            self.targets()?
                .iter()
                .any(|target| target["targetId"] == self.target["targetId"]),
            "Original tab lost",
        )?;
        Ok(())
    }
    pub(super) fn reopen_test_tab(
        &mut self,
        initial: &HashSet<Value>,
        new: &Value,
        page: &str,
    ) -> Result<()> {
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "t", "-m", "shift", "-m", "ctrl",
        ])?;
        let reopened = wait("reopen closed tab", Duration::from_secs(15), || {
            Ok(self.targets()?.into_iter().find(|target| {
                target["type"] == "page"
                    && !initial.contains(&target["targetId"])
                    && target["targetId"] != new["targetId"]
                    && target["url"] == page
            }))
        })?;
        self.key(&["-M", "ctrl", "-k", "w", "-m", "ctrl"])?;
        wait("close reopened tab", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .iter()
                .all(|target| target["targetId"] != reopened["targetId"])
                .then_some(()))
        })?;
        wait(
            "original page input after tab lifecycle",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks.push("Native new, close and reopen affect captured tab identities and preserve original tab/input"
                .into());
        Ok(())
    }
    pub(super) fn page_zoom(&mut self) -> Result<()> {
        let ratio = self
            .evaluate("devicePixelRatio")?
            .as_f64()
            .ok_or("device ratio")?;
        self.key(&["-M", "ctrl", "-k", "=", "-m", "ctrl"])?;
        wait("native page zoom increase", Duration::from_secs(15), || {
            Ok((self.evaluate("devicePixelRatio")?.as_f64().unwrap_or(0.0) > ratio).then_some(()))
        })?;
        self.key(&["-M", "ctrl", "-k", "0", "-m", "ctrl"])?;
        wait("native zoom reset", Duration::from_secs(15), || {
            Ok((self.evaluate("devicePixelRatio")?.as_f64() == Some(ratio)).then_some(()))
        })?;
        self.checks
            .push("Native zoom increases actual page pixel ratio and reset restores it".into());
        Ok(())
    }
    pub(super) fn browser_fullscreen(&mut self) -> Result<()> {
        self.key(&["-k", "F11"])?;
        wait("browser fullscreen", Duration::from_secs(15), || {
            Ok((self.current_main()?["fullscreen_mode"] == 1).then_some(()))
        })?;
        self.wait_capture(
            "document.querySelector('#sample')",
            "browser-fullscreen.png",
            None,
            None,
        )?;
        self.key(&["-k", "F11"])?;
        wait("browser fullscreen return", Duration::from_secs(15), || {
            Ok((self.current_main()?["fullscreen_mode"] == 0).then_some(()))
        })?;
        wait(
            "input restored after browser fullscreen",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks.push("Native browser fullscreen enters/exits actual compositor state and restores page input"
                .into());
        Ok(())
    }
}
