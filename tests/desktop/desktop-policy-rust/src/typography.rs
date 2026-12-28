//! Live enlarged Files and Calendar text and keyboard routing in a private compositor.
use super::*;

#[cfg(test)]
mod role_contract {
    use std::fs;
    use std::path::Path;

    fn shell() -> std::path::PathBuf {
        if let Some(source) = option_env!("LUMEN_SHELL_SOURCE_DIR") {
            return std::path::PathBuf::from(source);
        }
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../res/lumen-desktop/shell")
    }

    #[test]
    fn ordinary_sizes_use_named_roles() {
        let root = shell();
        let theme = fs::read_to_string(root.join("Theme.qml")).unwrap();
        for (role, size) in [
            ("caption", 10),
            ("metadata", 11),
            ("label", 12),
            ("body", 13),
            ("subheading", 15),
            ("title", 16),
            ("dialogHeading", 17),
            ("heading", 18),
            ("display", 29),
        ] {
            assert!(
                theme.contains(&format!("{role}:{size}")),
                "missing base role {role}"
            );
        }
        assert!(theme.contains("return textSize(typography[role]"));
        assert!(
            fs::read_to_string(root.join("PanelLabel.qml"))
                .unwrap()
                .contains("font.pixelSize: Theme.textRole(textRole)")
        );
        for name in ["FilesWindow.qml", "CalendarWindow.qml", "ColumnView.qml"] {
            let source = fs::read_to_string(root.join(name)).unwrap();
            for line in source.lines() {
                let text = line.trim();
                if super::literal_size(text) {
                    assert!(
                        text.contains("fixed mark symbol")
                            || text.contains("FileLinks.badge(modelData)"),
                        "unnamed ordinary text size in {name}: {text}"
                    );
                }
            }
        }
        let calendar = fs::read_to_string(root.join("CalendarWindow.qml")).unwrap();
        for marker in [
            "contentWidth:main.width;contentHeight:main.height",
            "Math.max(calendarViewport.availableWidth,(root.view===\"Day\"?160:420)*Theme.textScale)",
            "onActiveFocusItemChanged()",
        ] {
            assert!(
                calendar.contains(marker),
                "calendar lost scalable scroll contract: {marker}"
            );
        }
    }
}

fn state(ctx: &Context, consumer: &str) -> Result<Value> {
    Ok(serde_json::from_str(&ctx.ipc("status", &[consumer])?)?)
}

fn appearance(ctx: &Context, palette: &Value, mode: &str) -> Result<()> {
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({
            "font": palette["font"], "palette": palette[mode],
            "preferences": {"textScale":1.5,"reduceMotion":true,"reduceTransparency":true}
        }),
    )
}

mod calendar;
mod files;
fn launch(ctx: &mut Context) -> Result<()> {
    ctx.vars
        .insert("LUMEN_UNIFIED_OWNED_HEADERS".into(), "1".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_CONTROLS".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NATIVE_WINDOW_ACTIONS".into(), "0".into());
    ctx.vars.insert("LUMEN_LAUNCH_SCOPES".into(), "0".into());
    ctx.vars
        .insert("LUMEN_NEARBY_SHARING_PROVIDER".into(), "".into());
    let qml = path(&ctx.qml);
    ctx.launch("quickshell", &["-p", &qml], "typography-shell.log", false)?;
    // Keep a virtual keyboard attached while individual key events are sent.
    // Otherwise a one-shot wtype device can retire the compositor keyboard focus.
    ctx.launch("wtype", &["-s", "60000"], "typography-keyboard.log", false)?;
    Ok(())
}
pub fn run(ctx: &mut Context) -> Result<()> {
    launch(ctx)?;
    wait("typography IPC", || {
        Ok((ctx.ipc("ready", &[])? == "true").then_some(()))
    })?;
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    let mut checks = Vec::new();
    for mode in ["light", "dark"] {
        appearance(ctx, &palette, mode)?;
        checks.push(files::check(ctx, &palette, mode)?);
        checks.push(calendar::check(ctx, &palette, mode)?);
    }
    let document = ctx.root.0.join("Documents/An ordinary document.txt");
    need(
        fs::read_to_string(document)? == "Private fixture unchanged\n",
        "Fixture document changed",
    )?;
    let log = fs::read_to_string(ctx.opt.output.join("typography-shell.log"))?;
    need(
        ![
            "ReferenceError",
            "TypeError",
            "binding loop",
            "Failed to load configuration",
        ]
        .iter()
        .any(|v| log.contains(v)),
        format!("QML runtime warning: {log}"),
    )?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"checks":checks}),
    )?;
    println!("PASS live owned typography keyboard and paint");
    Ok(())
}
fn constrain(ctx: &Context, consumer: &str) -> Result<()> {
    let title = state(ctx, consumer)?["title"]
        .as_str()
        .ok_or_else(|| fail(format!("Missing {consumer} title")))?
        .to_owned();
    let node = find_node(&ctx.tree()?, |node| {
        node["app_id"] == "org.quickshell" && node["name"] == title
    })
    .ok_or_else(|| fail(format!("Missing native {consumer} window")))?;
    let id = node["id"]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing {consumer} container ID")))?;
    ctx.checked(&format!(
        "[con_id={id}] resize set width 480 px height 320 px, focus"
    ))?;
    wait(&format!("constrained {consumer} window"), || {
        Ok(
            (state(ctx, consumer)?["width"] == 480 && state(ctx, consumer)?["active"] == true)
                .then_some(()),
        )
    })?;
    Ok(())
}
#[cfg(test)]
fn literal_size(text: &str) -> bool {
    text.split("font.pixelSize:")
        .nth(1)
        .is_some_and(|value| value.trim_start().starts_with(|c: char| c.is_ascii_digit()))
}
