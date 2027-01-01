use super::{Bridge, Command, ProfileResult, Stdio, Value, active_policies, atomic, json};
fn alert(title: &str, message: &str) {
    let _ = Command::new("zenity")
        .args([
            "--error",
            &format!("--title={title}"),
            &format!("--text={message}"),
        ])
        .status();
}

fn requires_private_review(bridge: &Bridge, proposed: &Value) -> bool {
    if bridge.app == "prism" {
        let changed = &proposed["prismlauncher.cfg"];
        let original = &bridge.policies["prismlauncher.cfg"];
        for key in [
            "Env",
            "JvmArgs",
            "PreLaunchCommand",
            "PostExitCommand",
            "WrapperCommand",
        ] {
            if changed[key] != original[key] {
                return true;
            }
        }
    }
    false
}
pub(super) fn finish(bridge: &Bridge, proposed: Value, status: i32) -> ProfileResult<i32> {
    if requires_private_review(bridge, &proposed) {
        atomic(
            &bridge.state.join("private-preference-proposal.json"),
            &json!({"status":"needs-private-review","preferences":proposed}),
        )?;
        bridge.project(&bridge.policies)?;
        alert(
            "Private configuration needs review",
            "Command and environment preferences may contain secrets. They were not copied into the public Nix store. \
                State and credentials were preserved. A private draft was saved for review; these fields need secret \
                handling before they can be applied.",
        );
        return Ok(status);
    }
    let current = active_policies(&bridge.app)?;
    if proposed != bridge.policies && current != bridge.policies {
        atomic(
            &bridge.state.join("preference-proposal.json"),
            &json!({"status":"configuration-conflict","preferences":proposed}),
        )?;
        bridge.project(&current)?;
        alert(
            "Preferences changed elsewhere",
            "Nix preferences changed while the app was open. Your working state and a private preference draft were \
                saved; the newer Nix configuration was preserved.",
        );
        return Ok(status);
    }
    if proposed != bridge.policies {
        request_application(bridge, &proposed)?;
    }
    bridge.project(&active_policies(&bridge.app)?)?;
    Ok(status)
}

fn request_application(bridge: &Bridge, proposed: &Value) -> ProfileResult<()> {
    let question = format!(
        "Save the preference changes from {} to NixOS?\n\nThis rebuilds the system and requests authentication. Recent \
            documents and window state are already saved. The preferences will take effect on the next launch.",
        bridge.app
    );
    let accepted = Command::new("zenity")
        .args([
            "--question",
            "--title=Apply NixOS preferences",
            &format!("--text={question}"),
        ])
        .status()
        .is_ok_and(|status| status.success());
    if accepted {
        let encoded = serde_json::to_string(&proposed).map_err(|error| error.to_string())?;
        let result = Command::new("lumen-nix-settings")
            .args(["set-application", &bridge.app, &encoded])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        if !result.is_ok_and(|output| output.status.success()) {
            alert(
                "NixOS preferences not applied",
                "The rebuild or authentication failed. Your working state was saved; previous configured preferences \
                    remain active.",
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use super::*;

    #[test]
    fn prism_command_and_environment_changes_require_private_review() {
        let bridge = Bridge::new(
            "prism",
            json!({"prismlauncher.cfg": {}}),
            json!({}),
            crate::projection::Roots {
                profile: PathBuf::new(),
                state: PathBuf::new(),
                cache: PathBuf::new(),
            },
            json!({}),
        );
        assert!(!requires_private_review(&bridge, &bridge.policies));
        for key in [
            "Env",
            "JvmArgs",
            "PreLaunchCommand",
            "PostExitCommand",
            "WrapperCommand",
        ] {
            let mut proposal = bridge.policies.clone();
            proposal["prismlauncher.cfg"][key] = json!("test");
            assert!(requires_private_review(&bridge, &proposal), "{key}");
        }
    }
}
