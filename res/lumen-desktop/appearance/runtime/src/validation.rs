use super::{ACCENTS, Value};
pub(super) fn valid(key: &str, value: &Value) -> bool {
    match key {
        "textScale" => value
            .as_f64()
            .is_some_and(|v| [1.0, 1.15, 1.3, 1.5].contains(&v)),
        "mode" => value
            .as_str()
            .is_some_and(|v| ["auto", "light", "dark", "black"].contains(&v)),
        "iconAppearance" => value
            .as_str()
            .is_some_and(|v| ["default", "auto", "dark"].contains(&v)),
        "accent" => value
            .as_str()
            .is_some_and(|v| ACCENTS.iter().any(|(name, _, _)| *name == v)),
        "switchToAppSpace" | "dockMagnification" | "reduceMotion" | "reduceTransparency"
        | "increaseContrast" | "dockRecentApps" | "dockIndicators" | "dockAutoHide" => {
            value.is_boolean()
        }
        "scrollbars" => value
            .as_str()
            .is_some_and(|v| ["auto", "when_scrolling", "always"].contains(&v)),
        "sidebarIconSize" => value
            .as_str()
            .is_some_and(|v| ["small", "medium", "large"].contains(&v)),
        "dockPosition" => value
            .as_str()
            .is_some_and(|v| ["bottom", "left", "right"].contains(&v)),
        "dockSize" => value.as_u64().is_some_and(|v| (32..=72).contains(&v)),

        "dockPins" => pins(value),
        "dockFiles" => files(value),
        "dockFolders" => folders(value),
        _ => false,
    }
}

fn local_path(path: &str) -> bool {
    path.starts_with('/') && path.len() <= 4096 && !path.chars().any(|c| (c as u32) < 32)
}

fn pins(value: &Value) -> bool {
    value.is_null()
        || value.as_array().is_some_and(|rows| {
            let mut seen = std::collections::HashSet::new();
            rows.iter().all(|row| {
                row.as_str().is_some_and(|id| {
                    !id.is_empty()
                        && id.len() <= 256
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                        && seen.insert(id)
                })
            })
        })
}
fn files(value: &Value) -> bool {
    value.as_array().is_some_and(|rows| {
        let mut seen = std::collections::HashSet::new();
        rows.iter().all(|row| {
            row.as_str()
                .is_some_and(|path| local_path(path) && seen.insert(path))
        })
    })
}
fn folders(value: &Value) -> bool {
    value.as_array().is_some_and(|rows| {
        let mut seen = std::collections::HashSet::new();
        rows.iter().all(|row| {
            row.as_object().is_some_and(|folder| {
                folder.keys().all(|key| {
                    ["path", "sort", "descending", "presentation"].contains(&key.as_str())
                }) && folder
                    .get("path")
                    .and_then(Value::as_str)
                    .is_some_and(|path| local_path(path) && seen.insert(path))
                    && folder
                        .get("sort")
                        .map(Value::as_str)
                        .unwrap_or(Some("modified"))
                        .is_some_and(|v| ["name", "modified", "size", "type"].contains(&v))
                    && folder
                        .get("descending")
                        .map(Value::as_bool)
                        .unwrap_or(Some(true))
                        .is_some()
                    && folder
                        .get("presentation")
                        .map(Value::as_str)
                        .unwrap_or(Some("auto"))
                        .is_some_and(|v| ["list", "grid", "auto"].contains(&v))
            })
        })
    })
}
mod options;
pub(super) use options::valid_option;
