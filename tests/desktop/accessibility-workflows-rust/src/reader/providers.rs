use super::*;

impl Harness {
    pub(super) fn check_refresh(
        &mut self,
        fixture: &std::path::Path,
        checks: &mut Vec<String>,
        query: &(String, String),
        caret: i32,
        selected: &Value,
    ) -> Result<()> {
        self.reader_ipc(fixture, "update")?;
        wait("actual provider update", || {
            Ok(self.reader_state(fixture)?["results"]
                .as_array()
                .is_some_and(|rows| rows.contains(&json!("fixture.gamma")))
                .then_some(()))
        })?;
        let state = self.reader_state(fixture)?;
        ensure(
            state["query"] == "Sentinel" && state["selected"] == *selected,
            "Provider update changed query or selection",
        )?;
        ensure(
            self.text_caret(query)? == caret,
            "Provider update changed query caret",
        )?;
        checks.push("provider update preserves query caret and captured selected identity".into());
        Ok(())
    }
}

impl Harness {
    pub(super) fn check_removed(
        &mut self,
        fixture: &std::path::Path,
        alpha: &(String, String),
        checks: &mut Vec<String>,
    ) -> Result<()> {
        self.reader_ipc(fixture, "remove")?;
        wait("removed captured result", || {
            Ok(self.reader_state(fixture)?["results"]
                .as_array()
                .is_some_and(|rows| !rows.contains(&json!("fixture.alpha")))
                .then_some(()))
        })?;
        let _ = self.action_ref(alpha);
        ensure(
            self.reader_state(fixture)?["launched"]
                .as_array()
                .is_some_and(|rows| rows.is_empty()),
            "Retired accessible result launched a replacement",
        )?;
        checks.push("retired accessible result cannot launch a replacement".into());
        Ok(())
    }
}

impl Harness {
    pub(super) fn check_idle(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        let idle_start = self.speech_messages(tool, protocol)?.len();
        thread::sleep(Duration::from_secs(2));
        let idle = self.speech_messages(tool, protocol)?;
        ensure(
            idle.iter()
                .skip(idle_start)
                .filter(|message| {
                    message["plainText"]
                        .as_str()
                        .is_some_and(|v| v.contains("Sentinel"))
                })
                .count()
                <= 1,
            "Idle results repeat endlessly",
        )?;
        checks.push("settled search produces no repeated idle result stream".into());
        Ok(())
    }
}

impl Harness {
    pub(super) fn open_stack(
        &mut self,
        tool: &std::path::Path,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
        a11y: &Connection,
    ) -> Result<()> {
        self.reader_ipc(fixture, "notifications")?;
        let collapsed = wait("collapsed production notification", || {
            self.find_named(
                a11y,
                "Sentinel Inbox, Sentinel First, 2 notifications. Expand stack",
            )
        })?;
        self.focus_ref(&collapsed)?;
        wait("collapsed stack speech", || {
            Ok(self
                .spoken(tool, protocol, "Expand stack", 0)?
                .then_some(()))
        })?;
        self.call(&["wtype".into(), "-k".into(), "Return".into()])?;
        let first = wait("expanded first notification", || {
            self.find_named(a11y, "Sentinel Inbox, Sentinel First")
        })?;
        self.focus_ref(&first)?;
        wait("first notification speech", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel First", 0)?
                .then_some(()))
        })?;
        wait("first notification body", || {
            Ok(self
                .spoken(tool, protocol, "Sentinel Orchard", 0)?
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn second_item(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        a11y: &Connection,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        let second = wait("expanded second notification", || {
            self.find_named(a11y, "Sentinel Inbox, Sentinel Second")
        })?;
        self.focus_ref(&second)?;
        wait("second notification speech", || {
            Ok((self.spoken(tool, protocol, "Sentinel Second", 0)?
                && self.spoken(tool, protocol, "Sentinel Harbour", 0)?)
            .then_some(()))
        })?;
        checks.push(
            "production notification stack expands by keyboard and reader speaks ordered cards"
                .into(),
        );
        Ok(())
    }
}

impl Harness {
    pub(super) fn query_selection(
        &mut self,
        fixture: &std::path::Path,
        a11y: &Connection,
    ) -> Result<((String, String), i32, Value)> {
        let query = wait("query accessible", || {
            self.find_named(
                a11y,
                "Search applications, files, actions and clipboard history",
            )
        })?;
        let caret = self.text_caret(&query)?;
        let selected = self.reader_state(fixture)?["selected"].clone();
        Ok((query, caret, selected))
    }
}
