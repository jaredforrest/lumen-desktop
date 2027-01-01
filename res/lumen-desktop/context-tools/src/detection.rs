use super::{HashSet, NaiveDate, Regex, ToolResult, Value, json};
pub(super) fn quoted(value: &str, keep_slash: bool) -> String {
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~@".contains(&byte) || (keep_slash && byte == b'/')
        {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

pub(super) fn detectors(text: &str) -> ToolResult<Value> {
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |label: String, uri: String| {
        if rows.len() < 40 && seen.insert(uri.clone()) {
            rows.push(json!({"label":label,"uri":uri}));
        }
    };
    for item in Regex::new(r#"https?://[^\s<>\"]+"#)
        .map_err(|error| error.to_string())?
        .find_iter(text)
    {
        let uri = item
            .as_str()
            .trim_end_matches([',', '.', ';', ')'])
            .to_owned();
        add(uri.clone(), uri);
    }
    for item in Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b")
        .map_err(|error| error.to_string())?
        .find_iter(text)
    {
        let address = item.as_str();
        add(
            format!("Email {address}"),
            format!("mailto:{}", quoted(address, false)),
        );
    }
    phone_numbers(text, &mut add)?;
    for item in Regex::new(r"\b\d{4}-\d{2}-\d{2}\b")
        .map_err(|error| error.to_string())?
        .find_iter(text)
    {
        if let Ok(date) = NaiveDate::parse_from_str(item.as_str(), "%Y-%m-%d") {
            add(date.format("%A, %B %d, %Y").to_string(), String::new());
        }
    }
    Ok(json!({"actions":rows}))
}

fn phone_numbers(text: &str, add: &mut impl FnMut(String, String)) -> ToolResult<()> {
    for item in Regex::new(r"\+?[0-9][0-9 ()-]{7,}[0-9]")
        .map_err(|error| error.to_string())?
        .find_iter(text)
    {
        if text[..item.start()]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
            || text[item.end()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let number = item.as_str();
        let digits: String = number
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '+')
            .collect();
        if (10..=15).contains(&digits.trim_start_matches('+').len()) {
            add(format!("Call {number}"), format!("tel:{digits}"));
        }
    }
    Ok(())
}
