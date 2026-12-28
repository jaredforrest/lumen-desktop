use super::{HashMap, Value, base_key, json};

fn by_text<'a>(data: &'a Value, records: &'a [Value]) -> HashMap<&'a str, &'a Value> {
    let mut lookup = HashMap::new();
    let variants = data["variants"]
        .as_object()
        .into_iter()
        .flat_map(|groups| groups.values())
        .filter_map(Value::as_array)
        .flatten();
    for item in variants.chain(records) {
        if let Some(text) = item["text"].as_str() {
            lookup.insert(text, item);
        }
    }
    lookup
}

pub fn render_sections(
    data: &Value,
    state: &Value,
    section: &str,
    query: &str,
    expanded: bool,
) -> Value {
    let Some(records) = data["records"].as_array() else {
        return json!([]);
    };
    let lookup = by_text(data, records);
    let trimmed = query.trim().to_lowercase();
    let mut sections: Vec<(&str, Vec<Value>)> = Vec::new();
    if !trimmed.is_empty() {
        let items = search(records, &trimmed);
        sections.push(("Search Results", items));
    } else if section == "Recent" {
        let mut recent = saved(&state["recent"], &lookup);
        if !expanded {
            recent.truncate(16);
        }
        if !recent.is_empty() {
            sections.push(("Recently Used", recent));
        }
        sections.push((
            "Smileys & People",
            records
                .iter()
                .filter(|item| item["group"] == "Smileys & People")
                .cloned()
                .collect(),
        ));
    } else if section == "Favorites" {
        sections.push(("Favourites", saved(&state["favorites"], &lookup)));
    } else {
        sections.push((
            section,
            records
                .iter()
                .filter(|item| item["group"] == section || item["section"] == section)
                .cloned()
                .collect(),
        ));
    }
    render(sections, state, &lookup)
}
fn saved(values: &Value, lookup: &HashMap<&str, &Value>) -> Vec<Value> {
    values
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|text| {
            text.as_str()
                .and_then(|text| lookup.get(text))
                .map(|item| (*item).clone())
        })
        .collect()
}
fn search(records: &[Value], trimmed: &str) -> Vec<Value> {
    let normalized = trimmed.replace(['_', '-'], " ");
    let words: Vec<&str> = normalized.split_whitespace().collect();
    let items = records
        .iter()
        .filter(|item| {
            let text = item["text"].as_str().unwrap_or("");
            let codes = text
                .chars()
                .map(|ch| format!("{:04x}", ch as u32))
                .collect::<Vec<_>>()
                .join(" ");
            let haystack = format!("{} {text} {codes}", item["name"].as_str().unwrap_or(""))
                .to_lowercase()
                .replace('-', " ");
            words
                .iter()
                .all(|word| haystack.contains(word.strip_prefix("u+").unwrap_or(word)))
        })
        .cloned()
        .collect();
    items
}
fn render(
    sections: Vec<(&str, Vec<Value>)>,
    state: &Value,
    lookup: &HashMap<&str, &Value>,
) -> Value {
    Value::Array(
        sections
            .into_iter()
            .map(|(title, items)| {
                let items: Vec<Value> = if title == "Recently Used" || title == "Favourites" {
                    items
                } else {
                    items
                        .into_iter()
                        .map(|item| {
                            let text = item["text"].as_str().unwrap_or("");
                            let selected = state["tones"][base_key(text)]
                                .as_str()
                                .and_then(|text| lookup.get(text));
                            selected.map(|item| (*item).clone()).unwrap_or(item)
                        })
                        .collect()
                };
                json!({"title":title,"items":items})
            })
            .collect(),
    )
}
