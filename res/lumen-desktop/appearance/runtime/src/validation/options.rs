use super::{Value, valid};
pub(crate) fn valid_option(section: &str, key: &str, value: &Value) -> bool {
    match section {
        "appearance" => valid(key, value),

        "desktop" => desktop(key, value),
        "windows" => windows(key, value),
        "search" => search(key, value),
        "controlCentre" => control(key, value),
        "menuBar" => menu(key, value),
        "notifications" => {
            key == "preview"
                && value
                    .as_str()
                    .is_some_and(|v| ["always", "never"].contains(&v))
        }
        _ => false,
    }
}

fn unique_names(value: &Value, allowed: &[&str], exact: bool) -> bool {
    let Some(rows) = value.as_array() else {
        return false;
    };
    let mut seen = std::collections::HashSet::new();
    rows.iter().all(|row| {
        row.as_str()
            .is_some_and(|name| allowed.contains(&name) && seen.insert(name))
    }) && (!exact || rows.len() == allowed.len())
}

fn locale(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let (language, country) = value.split_once('_').unwrap_or((value, ""));
    (2..=3).contains(&language.len())
        && language.bytes().all(|b| b.is_ascii_lowercase())
        && (!value.contains('_')
            || country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase()))
}

fn desktop(key: &str, value: &Value) -> bool {
    match key {
        "showFiles" | "fileDescending" => value.is_boolean(),
        "fileSort" => value
            .as_str()
            .is_some_and(|v| ["name", "modified", "size", "kind"].contains(&v)),
        _ => false,
    }
}
fn windows(key: &str, value: &Value) -> bool {
    match key {
        "groupWindowMode" => value
            .as_str()
            .is_some_and(|v| ["all_together", "one_at_a_time"].contains(&v)),
        "tileMargins" | "edgeTiling" | "optionTiling" | "topEdgeFill" | "topEdgeOverview" => {
            value.is_boolean()
        }
        "tileGap" => value.as_u64().is_some_and(|v| v <= 32),
        "titlebarDoubleClick" => value
            .as_str()
            .is_some_and(|v| ["fill", "zoom", "minimize", "none"].contains(&v)),
        _ => false,
    }
}
fn search(key: &str, value: &Value) -> bool {
    match key {
        "queryHistory" => value.is_boolean(),
        "disabledProviders" => unique_names(
            value,
            &["applications", "files", "actions", "clipboard"],
            false,
        ),
        _ => false,
    }
}
fn control(key: &str, value: &Value) -> bool {
    match key {
        "order" => unique_names(
            value,
            &[
                "wifi",
                "bluetooth",
                "sharing",
                "media",
                "displays",
                "appearance",
                "focus",
                "brightness",
                "sound",
            ],
            true,
        ),
        "hidden" => unique_names(
            value,
            &[
                "wifi",
                "bluetooth",
                "sharing",
                "media",
                "displays",
                "appearance",
                "focus",
                "brightness",
                "sound",
            ],
            false,
        ),
        _ => false,
    }
}
fn menu(key: &str, value: &Value) -> bool {
    match key {
        "order" => unique_names(
            value,
            &["battery", "sound", "focus", "search", "controls"],
            true,
        ),
        "visibility" => value
            .as_str()
            .is_some_and(|v| ["always", "desktop", "fullscreen", "auto_hide"].contains(&v)),
        "fullscreenVisibility" => value
            .as_str()
            .is_some_and(|v| ["automatic", "always"].contains(&v)),
        "hourCycle" => value
            .as_str()
            .is_some_and(|v| ["locale", "12", "24"].contains(&v)),
        "locale" => value.as_str().is_some_and(|v| locale(v)),
        "showDate" | "showWeekday" | "showSeconds" => value.is_boolean(),
        _ => false,
    }
}
