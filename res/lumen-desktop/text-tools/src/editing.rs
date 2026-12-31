use super::{Duration, Instant, Result, Value, command, json, output, text, thread};
pub(super) fn selection() -> Result<String> {
    let text = output(
        "wl-paste",
        &["--primary", "--no-newline", "--type", "text"],
        3,
    )
    .map_err(|_| {
        "This app does not expose selected text. Paste text into this panel to use the tools."
            .to_owned()
    })?;
    if text.trim().is_empty() || text.chars().count() > 16384 {
        return Err("Select between 1 and 16,384 characters".into());
    }
    Ok(text)
}
pub(super) fn valid_lookup(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && word.len() <= 80
        && chars.all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '\'' || c == '-')
}
fn focused(node: &Value) -> Option<i64> {
    if node["focused"] == true
        && ["con", "floating_con"].contains(&node["type"].as_str().unwrap_or(""))
    {
        return node["id"].as_i64();
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                if let Some(id) = focused(child) {
                    return Some(id);
                }
            }
        }
    }
    None
}
pub(super) fn insert(data: &Value) -> Result<Value> {
    let content = text(data)?;
    let target = data["target"].as_i64().ok_or("Invalid target")?;
    let deadline = Instant::now() + Duration::from_millis(600);
    while Instant::now() < deadline {
        let tree: Value = serde_json::from_str(&output("swaymsg", &["-r", "-t", "get_tree"], 2)?)
            .map_err(|e| e.to_string())?;
        if let Some(id) = focused(&tree) {
            if id != target {
                return Err(
                    "The original text field is no longer focused; nothing was inserted".into(),
                );
            }
            command("wtype", &["--", content], None, Duration::from_secs(15))?;
            return Ok(json!({"ok":true}));
        }
        thread::sleep(Duration::from_millis(30));
    }
    Err("The original window did not regain focus".into())
}
pub(super) fn lookup(data: &Value) -> Result<Value> {
    let word = text(data)?.trim();
    if !valid_lookup(word) {
        return Err("Look up one English word or short phrase".into());
    }
    let result = output("wn", &[word, "-over"], 6)?;
    let definition = result.chars().take(24000).collect::<String>();
    Ok(
        json!({"definition":if definition.trim().is_empty() { "No entry in the local English dictionary" }
                else { definition.trim() }}),
    )
}
