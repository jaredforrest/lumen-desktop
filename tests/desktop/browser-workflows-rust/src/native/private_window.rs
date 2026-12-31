use super::*;

impl Native {
    pub(super) fn open_private_page(&mut self) -> Result<(Value, String, Value)> {
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "n", "-m", "shift", "-m", "ctrl",
        ])?;
        let private = self.wait_window(
            |row| !existing.contains(&row["id"]),
            "actual private window",
        )?;
        self.capture("private-window-opening.png")?;
        let private_url = format!(
            "{}/page?visit=private&marker=private",
            self.server.as_ref().ok_or("server")?.origin()
        );
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&[&private_url])?;
        self.key(&["-k", "Return"])?;
        let target = wait("actual private target", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .into_iter()
                .find(|row| row["url"] == private_url))
        })?;
        ensure(
            !target["browserContextId"].is_null()
                && target["browserContextId"] != self.target["browserContextId"],
            "Private browser context not distinct",
        )?;
        Ok((private, private_url, target))
    }
    pub(super) fn verify_private_storage(&mut self, private: &Value, target: &Value) -> Result<()> {
        let session = self.cdp(
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
            None,
        )?["sessionId"]
            .as_str()
            .ok_or("private session")?
            .to_string();
        wait("private local page", Duration::from_secs(15), || {
            Ok(
                (self.evaluate_session("document.readyState", &session)? == "complete")
                    .then_some(()),
            )
        })?;
        ensure(
            self.evaluate_session(
                "document.cookie==='' && localStorage.getItem('fixture_marker')===null",
                &session,
            )? == true,
            "Private storage not isolated",
        )?;
        self.click_expression(
            "document.querySelector('#set-marker')",
            Some(&session),
            Some(private),
        )?;
        wait(
            "private independent storage",
            Duration::from_secs(15),
            || {
                Ok((self.evaluate_session("document.cookie.includes('fixture_marker=private') && \
                    localStorage.getItem('fixture_marker')==='private'",&session)?==true).then_some(()))
            },
        )?;
        self.wait_capture(
            "document.querySelector('#status')",
            "private-window.png",
            Some(&session),
            Some(private),
        )?;
        Ok(())
    }
    pub(super) fn close_private_page(&mut self, private: &Value) -> Result<()> {
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "w", "-m", "shift", "-m", "ctrl",
        ])?;
        wait("private window close", Duration::from_secs(15), || {
            Ok(self
                .windows()?
                .iter()
                .all(|row| row["id"] != private["id"])
                .then_some(()))
        })?;
        ensure(self.evaluate("document.cookie.includes('fixture_marker=normal') && \
            localStorage.getItem('fixture_marker')==='normal'")?==true,"Normal storage marker changed")?;
        self.checks.push("Native private window has distinct browser context and isolated real cookies/local storage"
                .into());
        Ok(())
    }
}
