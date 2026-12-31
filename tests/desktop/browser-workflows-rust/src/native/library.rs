use super::*;

impl Native {
    pub(super) fn library(&mut self) -> Result<()> {
        let normal = format!(
            "{}/page?visit=normal",
            self.server.as_ref().ok_or("server")?.origin()
        );
        let added = self.add_bookmark(&normal)?;
        let edited = self.edit_bookmark(&added)?;
        self.remove_bookmark(&added)?;
        self.mark_normal_page(&normal)?;
        let (private, private_url, target) = self.open_private_page()?;
        self.verify_private_storage(&private, &target)?;
        self.close_private_page(&private)?;
        let (sentinel, observed) = self.observe_history(&normal, &private_url)?;
        self.quit_from_menu()?;
        let persisted = crate::profile::history_urls(&self.profile)?;
        ensure(
            persisted.contains(&normal)
                && persisted.contains(&sentinel)
                && !persisted.contains(&private_url),
            "Private history leaked to durable history",
        )?;
        self.checks.push(
            "Private visit remains absent from actual normal history UI and durable history after native quit".into());
        save(
            &self.out.join("library-outcomes.json"),
            &json!({"added":added,"edited":edited,"removedId":added["id"],"privateWindow":private,
                    "privateTarget":target,"normalHistory":persisted,"providerHistory":observed}),
        )?;
        self.finish_result()
    }
    pub(super) fn mark_normal_page(&mut self, normal: &str) -> Result<()> {
        self.navigate("brave://history")?;
        wait(
            "normal visit in actual history provider UI",
            Duration::from_secs(15),
            || Ok(self.history_ui()?.contains(&json!(normal)).then_some(())),
        )?;
        self.capture("normal-history.png")?;
        self.navigate(&normal)?;
        self.wait_eval(
            "location.href",
            json!(normal),
            "return to normal page for storage",
        )?;
        self.click_page("#set-marker")?;
        ensure(self.evaluate("document.cookie.includes('fixture_marker=normal') && \
            localStorage.getItem('fixture_marker')==='normal'")?==true,"Normal storage marker absent")?;
        Ok(())
    }
    pub(super) fn observe_history(
        &mut self,
        normal: &str,
        private_url: &str,
    ) -> Result<(String, Vec<Value>)> {
        let sentinel = format!(
            "{}/page?visit=after-private",
            self.server.as_ref().ok_or("server")?.origin()
        );
        self.navigate(&sentinel)?;
        self.wait_eval(
            "location.href",
            json!(sentinel),
            "post-private normal visit",
        )?;
        self.navigate("brave://history")?;
        let observed = wait(
            "actual history provider after private window close",
            Duration::from_secs(15),
            || {
                let rows = self.history_ui()?;
                Ok(rows.contains(&json!(sentinel)).then_some(rows))
            },
        )?;
        save(
            &self.out.join("history-provider-observed.json"),
            &json!({"normal":normal,"private":private_url,"sentinel":sentinel,"rows":observed}),
        )?;
        ensure(
            !observed.contains(&json!(private_url)) && observed.contains(&json!(normal)),
            "Private history leaked to normal provider",
        )?;
        self.capture("private-history-isolation.png")?;
        Ok((sentinel, observed))
    }
    pub(super) fn quit_from_menu(&mut self) -> Result<()> {
        let menu = wait(
            "actual captured application menu button",
            Duration::from_secs(15),
            || self.control("Brave", "button", Some("Customize and control Brave")),
        )?;
        self.click_accessible(&menu)?;
        let exit = wait(
            "actual browser Exit menu item",
            Duration::from_secs(15),
            || self.control("Exit", "menu item", None),
        )?;
        self.click_accessible(&exit)?;
        wait(
            "native browser quit and profile flush",
            Duration::from_secs(15),
            || {
                Ok(self
                    .browser
                    .as_mut()
                    .ok_or("browser")?
                    .exited()?
                    .then_some(()))
            },
        )?;
        Ok(())
    }
}
