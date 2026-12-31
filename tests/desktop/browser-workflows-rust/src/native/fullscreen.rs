use super::*;

impl Native {
    pub(super) fn page_fullscreen(&mut self) -> Result<()> {
        self.click_page("#fullscreen")?;
        wait("page fullscreen request", Duration::from_secs(15), || {
            Ok((self.evaluate("!!document.fullscreenElement")? == true).then_some(()))
        })?;
        wait(
            "page fullscreen native state",
            Duration::from_secs(15),
            || Ok((self.current_main()?["fullscreen_mode"] == 1).then_some(())),
        )?;
        self.fullscreen_readback()?;
        self.key(&["-k", "Escape"])?;
        wait("page fullscreen Escape", Duration::from_secs(15), || {
            Ok((self.evaluate("!!document.fullscreenElement")? == false
                && self.current_main()?["fullscreen_mode"] == 0)
                .then_some(()))
        })?;
        ensure(
            self.evaluate("document.hasFocus()")? == true,
            "Input missing after page fullscreen",
        )?;
        self.checks.push("Actual page gesture fullscreen and native Escape reconcile page/native state and input"
                .into());
        self.finish_result()
    }
    pub(super) fn fullscreen_readback(&mut self) -> Result<()> {
        self.capture("page-fullscreen-before-readback.png")?;
        let native = self.current_main()?;
        let layout = self.cdp(
            "Page.getLayoutMetrics",
            json!({}),
            Some(&self.session.clone()),
        )?;
        let dom = self.evaluate("({width:innerWidth,height:innerHeight,dpr:devicePixelRatio})")?;
        save(
            &self.out.join("page-fullscreen-before-readback.json"),
            &json!({"native":native,"layout":layout,"dom":dom}),
        )?;
        self.wait_capture(
            "document.querySelector('#sample')",
            "page-fullscreen.png",
            None,
            None,
        )?;
        Ok(())
    }
}
