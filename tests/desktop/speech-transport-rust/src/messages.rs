use super::*;
pub(super) fn utterances(debug: &str) -> Result<Vec<String>> {
    let pattern = Regex::new(r"SPEECH OUTPUT: (.*)")?;
    Ok(pattern
        .captures_iter(debug)
        .map(|row| row[1].to_owned())
        .collect())
}

pub(super) fn plain_text(message: &str) -> String {
    if !message.trim_start().starts_with("<speak") {
        return message.to_owned();
    }
    let mut reader = quick_xml::Reader::from_str(message);
    let mut plain = String::new();
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Text(value)) => {
                let Some(text) = decode(value) else {
                    return message.to_owned();
                };
                plain.push_str(&text);
            }
            Ok(quick_xml::events::Event::CData(value)) => match value.decode() {
                Ok(text) => plain.push_str(&text),
                Err(_) => return message.to_owned(),
            },
            Ok(quick_xml::events::Event::GeneralRef(value)) => {
                let Some(text) = reference(value) else {
                    return message.to_owned();
                };
                plain.push_str(&text);
            }
            Ok(quick_xml::events::Event::Eof) => return plain,
            Err(_) => return message.to_owned(),
            _ => {}
        }
    }
}

pub(super) fn transport_messages(protocol: &str) -> Result<Vec<Value>> {
    let frames = Regex::new(r"(?s)\s(\d+):(DATA|REPLY):\|(.*?)\|(?: \(\d+\))?\n")?;
    let queued = Regex::new(r"225-(\d+)")?;
    let lifecycle = Regex::new(r"(?s)70[123]-(\d+).*?70[123] (BEGIN|END|CANCELED)")?;
    let mut clients = BTreeMap::<String, String>::new();
    let mut collecting = BTreeMap::<String, Vec<String>>::new();
    let mut pending = BTreeMap::<String, Value>::new();
    let mut messages = Vec::<Value>::new();
    let mut by_id = BTreeMap::<u64, usize>::new();
    for frame in frames.captures_iter(protocol) {
        let descriptor = &frame[1];
        let kind = &frame[2];
        let value = frame[3]
            .replace("\r\n", "\n")
            .trim_end_matches('\n')
            .to_owned();
        if kind == "DATA" {
            data(
                &frame,
                descriptor,
                value,
                &mut clients,
                &mut collecting,
                &mut pending,
            );
        } else if value.contains("225 OK MESSAGE QUEUED") && pending.contains_key(descriptor) {
            if let Some(found) = queued.captures(&value) {
                let id: u64 = found[1].parse()?;
                let mut message = pending.remove(descriptor).ok_or("Missing queued speech")?;
                message["id"] = json!(id);
                by_id.insert(id, messages.len());
                messages.push(message);
            }
        } else if let Some(event) = lifecycle.captures(&value) {
            record_event(&event, &by_id, &mut messages)?;
        }
    }
    Ok(messages)
}

fn decode(value: quick_xml::events::BytesText<'_>) -> Option<String> {
    let decoded = value.decode().ok()?;
    Some(quick_xml::escape::unescape(&decoded).ok()?.into_owned())
}
fn reference(value: quick_xml::events::BytesRef<'_>) -> Option<String> {
    if let Some(character) = value.resolve_char_ref().ok()? {
        return Some(character.to_string());
    }
    let decoded = value.decode().ok()?;
    quick_xml::escape::resolve_predefined_entity(&decoded).map(str::to_owned)
}
fn data(
    frame: &regex::Captures,
    descriptor: &str,
    value: String,
    clients: &mut BTreeMap<String, String>,
    collecting: &mut BTreeMap<String, Vec<String>>,
    pending: &mut BTreeMap<String, Value>,
) {
    if let Some(client) = value.strip_prefix("SET self CLIENT_NAME ") {
        clients.insert(descriptor.to_owned(), client.to_owned());
    } else if collecting.contains_key(descriptor) {
        if value == "." {
            let body = collecting.remove(descriptor).unwrap_or_default().join("\n");
            pending.insert(descriptor.to_owned(), json!({"client":clients.get(descriptor).cloned().unwrap_or_default(),
                        "text":body,"plainText":plain_text(&body),"offset":frame.get(0).map_or(0,
                        |value| value.start()),"events":[]}));
        } else if let Some(lines) = collecting.get_mut(descriptor) {
            lines.push(unstuff(value));
        }
    } else if value == "SPEAK" {
        collecting.insert(descriptor.to_owned(), Vec::new());
    }
}
fn record_event(
    event: &regex::Captures,
    by_id: &BTreeMap<u64, usize>,
    messages: &mut [Value],
) -> Result<()> {
    let id: u64 = event[1].parse()?;
    if let Some(index) = by_id.get(&id) {
        messages[*index]["events"]
            .as_array_mut()
            .ok_or("Invalid speech events")?
            .push(json!(&event[2]));
    }
    Ok(())
}
fn unstuff(value: String) -> String {
    if value.starts_with("..") {
        value[1..].to_owned()
    } else {
        value
    }
}
