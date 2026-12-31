use super::{Value, fold, json};
pub(super) fn sort(rows: &mut [Value], data: &Value) -> Result<(), String> {
    let sort = data["sort"].as_str().unwrap_or("name");
    if !["name", "modified", "size", "kind"].contains(&sort) {
        return Err("Unknown sort order".into());
    }
    if !data["foldersFirst"].is_null() && !data["foldersFirst"].is_boolean() {
        return Err("Folders-first must be a boolean".into());
    }
    let grouping = data["groupBy"].as_str().unwrap_or("none");
    if !["none", "kind"].contains(&grouping) {
        return Err("Unknown grouping".into());
    }
    rows.sort_by_key(|row| fold(row["name"].as_str().unwrap_or("")));
    rows.sort_by(|a, b| {
        let order = match sort {
            "modified" => a["mtime"]
                .as_f64()
                .unwrap_or(0.0)
                .total_cmp(&b["mtime"].as_f64().unwrap_or(0.0)),
            "size" => a["size"].as_u64().cmp(&b["size"].as_u64()),
            "kind" => a["kind"].as_str().cmp(&b["kind"].as_str()).then_with(|| {
                fold(a["name"].as_str().unwrap_or("")).cmp(&fold(b["name"].as_str().unwrap_or("")))
            }),
            _ => {
                fold(a["name"].as_str().unwrap_or("")).cmp(&fold(b["name"].as_str().unwrap_or("")))
            }
        };
        if data["descending"] == true {
            order.reverse()
        } else {
            order
        }
    });
    let folders_first = data["foldersFirst"] != false;
    if folders_first {
        rows.sort_by_key(|row| row["directory"] != true);
    }
    group(rows, folders_first, grouping);
    Ok(())
}
fn group(rows: &mut [Value], folders_first: bool, grouping: &str) {
    for row in rows.iter_mut() {
        let kind = row["kind"].as_str().unwrap_or("");
        row["group"] = json!(if row["directory"] == true {
            "Folders"
        } else if kind.starts_with("image/") {
            "Images"
        } else if kind.starts_with("audio/") {
            "Audio"
        } else if kind.starts_with("video/") {
            "Video"
        } else {
            "Documents"
        });
    }
    if grouping == "kind" {
        rows.sort_by_key(|row| {
            (
                if row["directory"] == true && folders_first {
                    0
                } else {
                    1
                },
                row["group"].as_str().unwrap_or("").to_owned(),
            )
        });
    }
}
