use super::{Args, Value, run};
fn enabled(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(true)
}
pub(crate) fn placement_commands(preferences: &Value, preferred_zoom: bool) -> Vec<String> {
    let mut commands = vec![format!(
        "lumen_window margins {}",
        if enabled(preferences, "tileMargins") {
            "enable"
        } else {
            "disable"
        }
    )];
    let action = preferences["titlebarDoubleClick"]
        .as_str()
        .unwrap_or("fill");
    if action != "zoom" || preferred_zoom {
        commands.push(format!("lumen_window titlebar-action {action}"));
    }
    commands
}

pub(super) fn set(
    args: &Args,
    capabilities: &Value,
    colors: &Value,
    windows: &Value,
    warnings: &mut Vec<String>,
) {
    let native_frame = capabilities["native_window_controls"]
        .as_bool()
        .unwrap_or(false);
    let layout = if native_frame {
        ":"
    } else {
        "close,minimize,maximize:"
    };
    if !run(
        "gsettings",
        &[
            "set",
            "org.gnome.desktop.wm.preferences",
            "button-layout",
            layout,
        ],
    ) {
        warnings.push("Could not update window-control ownership".into());
    }
    if native_frame {
        for state in ["focused", "focused_inactive", "unfocused"] {
            let foreground = colors[if state == "focused" { "text" } else { "muted" }]
                .as_str()
                .unwrap_or("");
            if !run(
                "swaymsg",
                &[
                    &format!("client.{state}"),
                    colors["border"].as_str().unwrap_or(""),
                    colors["background"].as_str().unwrap_or(""),
                    foreground,
                    colors["accent"].as_str().unwrap_or(""),
                    colors["border"].as_str().unwrap_or(""),
                ],
            ) {
                warnings.push("Could not update window-frame colours".into());
            }
        }
    }

    placement(args, capabilities, windows, warnings)
}
fn placement(args: &Args, capabilities: &Value, windows: &Value, warnings: &mut Vec<String>) {
    let placement_preferences = capabilities["window_placement_preferences"]
        .as_bool()
        .unwrap_or(false);
    let edge_preferences = capabilities["native_edge_tiling"] == true;
    let preferred_zoom = capabilities["native_preferred_zoom"] == true;
    if args.set_windows.is_some() && !placement_preferences {
        warnings.push(
            "Window placement preferences require the updated compositor at next login".into(),
        );
    }
    if placement_preferences {
        if windows["titlebarDoubleClick"] == "zoom" && !preferred_zoom {
            warnings
                .push("Preferred-size zoom requires the updated compositor at next login".into());
        }
        for command in placement_commands(windows, preferred_zoom) {
            if !run("swaymsg", &[&command]) {
                warnings.push("Could not apply window placement preference".into());
            }
        }
    }
    edges(args, edge_preferences, windows, warnings)
}
fn edges(args: &Args, edge_preferences: bool, windows: &Value, warnings: &mut Vec<String>) {
    if edge_preferences {
        let mut commands = vec![format!(
            "lumen_window tile-gap {}",
            windows["tileGap"].as_u64().unwrap_or(8)
        )];
        for (key, setting) in [
            ("edgeTiling", "edge-tiling"),
            ("optionTiling", "option-tiling"),
            ("topEdgeFill", "top-edge-fill"),
            ("topEdgeOverview", "top-edge-overview"),
        ] {
            commands.push(format!(
                "lumen_window {setting} {}",
                if enabled(windows, key) {
                    "enable"
                } else {
                    "disable"
                }
            ));
        }
        for command in commands {
            if !run("swaymsg", &[&command]) {
                warnings.push("Could not apply window drag preference".into());
            }
        }
    } else if args.set_windows.as_ref().is_some_and(|(key, _)| {
        [
            "tileGap",
            "edgeTiling",
            "optionTiling",
            "topEdgeFill",
            "topEdgeOverview",
        ]
        .contains(&key.as_str())
    }) {
        warnings
            .push("Window drag preferences require the updated compositor at next login".into());
    }
}
