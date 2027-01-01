use super::*;

impl Native {
    fn verify_software_effects(&self) -> Result<()> {
        let proof = [
            "Creating scenefx FX renderer",
            "Using OpenGL ES",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ];
        let sway = text(&self.out.join("sway.log"))?;
        ensure(
            proof.iter().all(|phrase| sway.contains(phrase)),
            "Actual software effects renderer proof missing",
        )?;
        save(&self.out.join("software-effects-proof.json"), &json!(proof))?;
        Ok(())
    }

    pub(super) fn finish_result(&mut self) -> Result<()> {
        if self.opt.effects {
            self.verify_software_effects()?;
        }
        let actions = self.workflow_actions();
        for (capability, names) in actions {
            for name in names {
                self.inventory.record(
                    capability,
                    name,
                    "verified_compatible",
                    json!({"workflow":self.opt.workflow.as_str(),"checks":self.checks}),
                    "",
                )?;
            }
        }
        let raw = self.call(&["lumen-browser-invocation".into(), "--excluded-setup".into()])?;
        let excluded = raw
            .split('\0')
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>();
        save(
            &self.out.join("result.json"),
            &json!({
                "passed": true,
                "workflow": self.opt.workflow.as_str(),
                "checks": self.checks,
                "version": self.version,
                "browser": self.opt.browser,
                "command": self.command,
                "main": self.main,
                "profile": self.profile,
                "capabilities": self.inventory.snapshot(),
                "excludedSetup": excluded,
                "fontFixture": self.opt.font_directory,
                "isolation": "Private non-root filesystem/PID/network/IPC/UTS namespaces; loopback only; \
                    explicit private buses and profile",
                "notClaimed": [
                    "Whole multi-action requirement completion",
                    "Reference-exact appearance",
                    "Consumer private assets",
                    "Whole save workflow completion including errors and mount loss",
                    "Physical devices, real accounts or external networks"
                ]
            }),
        )?;
        Ok(())
    }
    pub(super) fn workflow_actions(&self) -> Vec<(&'static str, Vec<&'static str>)> {
        let mut actions: Vec<(&str, Vec<&str>)> =
            vec![("APP-BROWSE-02", vec!["edit_url", "select_url", "navigate"])];
        match self.opt.workflow {
            Workflow::Basic => {
                actions.push(("APP-BROWSE-01", vec!["new_tab", "close_tab", "reopen_tab"]));
                actions.push(("APP-BROWSE-08", vec!["zoom_in", "zoom_reset"]));
                actions.push((
                    "APP-BROWSE-09",
                    vec!["browser_fullscreen", "resume_page_input"],
                ));
            }
            Workflow::Downloads => actions.push((
                "APP-BROWSE-04",
                vec![
                    "running_download",
                    "completed_download_hash",
                    "pause_download",
                    "resume_download",
                    "cancel_download",
                    "downloads_manager",
                ],
            )),
            Workflow::Permissions => actions.push((
                "APP-BROWSE-05",
                vec![
                    "notifications_allow",
                    "notifications_deny",
                    "notifications_revoke",
                ],
            )),
            Workflow::Library => {
                actions.push((
                    "APP-BROWSE-03",
                    vec![
                        "bookmark_add",
                        "bookmark_edit",
                        "bookmark_delete",
                        "private_history_isolation",
                    ],
                ));
                actions.push((
                    "APP-BROWSE-06",
                    vec!["private_window", "cookie_isolation", "history_isolation"],
                ));
            }
            Workflow::PageFullscreen => actions.push((
                "APP-BROWSE-09",
                vec!["page_fullscreen", "escape_fullscreen", "resume_page_input"],
            )),
            _ => {}
        }
        actions
    }
}
