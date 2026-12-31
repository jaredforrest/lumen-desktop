use super::*;

impl Native {
    pub(super) fn permission_snapshot(&mut self, name: &str) -> Result<Vec<Value>> {
        let a11y = self.a11y.as_mut().ok_or("accessibility")?;
        let rows = a11y.snapshot()?;
        let start = Instant::now();
        let owners = crate::accessibility::Observer {
            provider: a11y,
            clock: || start.elapsed().as_secs_f64(),
        }
        .diagnostics()?;
        save(
            &self.out.join(format!("{name}-owners.json")),
            &json!(owners),
        )?;
        save(&self.out.join(format!("{name}.json")), &json!(rows))?;
        Ok(rows)
    }
    pub(super) fn permission_button(
        &mut self,
        name: &str,
        rows: Option<Vec<Value>>,
    ) -> Result<Option<Value>> {
        let rows = match rows {
            Some(rows) => rows,
            None => self.permission_snapshot("permission-current")?,
        };
        let found = rows
            .into_iter()
            .filter(|row| {
                row["states"]["showing"] == true
                    && row["pid"] == self.main["pid"]
                    && row["role"] == "button"
                    && row["name"] == name
            })
            .collect::<Vec<_>>();
        ensure(
            found.len() <= 1,
            format!("Ambiguous permission button {name}"),
        )?;
        Ok(found.into_iter().next())
    }
    pub(super) fn permission_activate(&mut self, row: &Value) -> Result<()> {
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(row)?;
        self.key(&["-k", "space"])
    }
    pub(super) fn permission_request(&mut self, decision: &str, expected: &str) -> Result<Value> {
        ensure(
            self.evaluate("Notification.permission")? == "default",
            "Permission not default before request",
        )?;
        self.click_page("#permission")?;
        let row = self.notification_control(decision, expected)?;
        self.capture(&format!("notification-{expected}-prompt.png"))?;
        self.permission_activate(&row)?;
        wait(
            &format!("actual origin notification {expected}"),
            Duration::from_secs(15),
            || {
                Ok(
                    (self.evaluate("document.querySelector('#status').textContent")? == expected
                        && self.evaluate("Notification.permission")? == expected)
                        .then_some(()),
                )
            },
        )?;
        self.capture(&format!("notification-{expected}.png"))?;
        Ok(row)
    }
    pub(super) fn notification_control(&mut self, decision: &str, expected: &str) -> Result<Value> {
        let row = wait(
            &format!("actual origin notification {decision} control"),
            Duration::from_secs(15),
            || {
                let rows =
                    self.permission_snapshot(&format!("notification-{expected}-controls"))?;
                let found = self.permission_button(decision, Some(rows.clone()))?;
                if found.is_some() {
                    let label = format!(
                        "{} wants to: Show notifications",
                        self.server.as_ref().ok_or("server")?.origin()
                    );
                    ensure(
                        rows.iter()
                            .any(|row| row["role"] == "alert" && row["name"] == label),
                        "Origin notification prompt absent",
                    )?;
                }
                Ok(found)
            },
        )?;
        Ok(row)
    }
    pub(super) fn permission_reset(&mut self) -> Result<()> {
        let site = wait(
            "site controls after prompt closes",
            Duration::from_secs(15),
            || self.permission_button("View site information", None),
        )?;
        self.permission_activate(&site)?;
        let rows = self.permission_snapshot("site-permission-controls")?;
        let origin = self.server.as_ref().ok_or("server")?.origin();
        let host = origin.strip_prefix("http://").unwrap_or(origin);
        ensure(
            rows.iter()
                .any(|row| row["role"] == "alert" && row["name"] == host),
            "Site controls alert absent",
        )?;
        self.capture("site-permission-controls.png")?;
        let reset = self
            .permission_button("Reset permission", Some(rows))?
            .ok_or("Reset permission button")?;
        self.permission_activate(&reset)?;
        wait(
            "native origin permission reset",
            Duration::from_secs(15),
            || Ok((self.evaluate("Notification.permission")? == "default").then_some(())),
        )?;
        self.reload_after_reset()
    }
    pub(super) fn reload_after_reset(&mut self) -> Result<()> {
        self.key(&["-k", "Escape"])?;
        self.key(&["-M", "ctrl", "-k", "r", "-m", "ctrl"])?;
        wait(
            "actual page reload after permission reset",
            Duration::from_secs(15),
            || {
                Ok(
                    (self.evaluate("document.querySelector('#status')?.textContent")?
                        == "No permission requested"
                        && self.evaluate("Notification.permission")? == "default")
                        .then_some(()),
                )
            },
        )
    }
    pub(super) fn permissions(&mut self) -> Result<()> {
        let denied = self.permission_request("Block", "denied")?;
        self.checks.push("Real notification prompt denial updates requesting page and captured origin permission"
                .into());
        self.permission_reset()?;
        self.checks.push("Actual site controls reset denied notification permission to default without a debugger grant"
                .into());
        let granted = self.permission_request("Allow", "granted")?;
        self.checks.push(
            "Real captured-origin notification Allow updates provider and requesting page".into(),
        );
        self.permission_reset()?;
        self.checks.push(
            "Actual site controls revoke granted notification permission back to default".into(),
        );
        save(
            &self.out.join("notification-permission-result.json"),
            &json!({"origin":self.server.as_ref().unwrap().origin(),"denied":denied,"granted":granted,
                    "finalPermission":self.evaluate("Notification.permission")?}),
        )?;
        self.finish_result()
    }
}
