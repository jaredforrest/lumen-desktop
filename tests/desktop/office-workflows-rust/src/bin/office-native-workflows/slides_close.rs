use super::*;
impl Native {
    pub(super) fn slides_close(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        self.presentation_escape(&expected, marker)?;
        let outcome = self.options.slides_close_outcome.clone();
        self.pointer_events(
            match outcome.as_str() {
                "cancel" => 777.0,
                "discard" => 592.0,
                _ => 854.0,
            },
            510.0,
            &["p", "r"],
        )?;
        if outcome == "cancel" {
            self.presentation_cancel(&expected, marker)?;
        } else {
            self.verify_release(
                &expected,
                marker,
                &outcome,
                "physical presentation close releases captured document",
                "Presentation close persisted wrong content",
            )?;
        }
        self.set_fact(
            "presentationCloseOutcome",
            json!({"choice":outcome,"savedSha256":sha(&self.source)?,"tree":self.tree()?}),
        );
        self.checks.push(
            format!(
                "Physical presentation {outcome} has independently validated saved-file and native-document outcome"));
        Ok(())
    }
    fn presentation_escape(&mut self, expected: &str, marker: &str) -> Result<()> {
        ensure(
            self.facts["closeProbeUi"]["dialog"] == "quit",
            "Presentation close prompt missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape cancels presentation dirty close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        ensure(
            self.native()?.is_some()
                && serde_json::to_string(&self.tool("inspect_slide", Some(json!({"index":0})))?)?
                    .contains(marker)
                && sha(&self.source)? == expected,
            "Presentation Escape lost document",
        )?;
        self.checks.push(
            "Physical Escape cancels presentation native close and preserves complete unsaved text and saved file"
                .into());
        self.kill_window()?;
        wait("repeated native presentation close prompts again", || {
            Ok((self.app_ui()?["dialog"] == "quit").then_some(()))
        })?;
        Ok(())
    }
    fn presentation_cancel(&mut self, expected: &str, marker: &str) -> Result<()> {
        wait(
            "physical presentation Cancel preserves its document",
            || Ok(self.app_ui()?["dialog"].is_null().then_some(())),
        )?;
        ensure(
            self.native()?.is_some()
                && self.control_command("document.inspect")?["dirty"] == true
                && serde_json::to_string(&self.tool("inspect_slide", Some(json!({"index":0})))?)?
                    .contains(marker)
                && sha(&self.source)? == expected,
            "Presentation Cancel lost document",
        )?;
        Ok(())
    }
}
