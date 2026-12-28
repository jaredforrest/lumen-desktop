pub(crate) fn series_identity(raw: &str) -> Option<(String, String, bool)> {
    // EDS components can contain vendor properties that the narrower Rust
    // iCalendar parser rejects. Only these three identity facts are needed to
    // group a full UID series; EDS itself remains the parser of event content.
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut()?.push_str(&line[1..]);
        } else {
            lines.push(line.to_owned());
        }
    }
    let mut uid = None;
    let mut rid = String::new();
    let mut recurring = false;
    for line in lines {
        let Some((property, value)) = line.split_once(':') else {
            continue;
        };
        match property.split(';').next()?.to_ascii_uppercase().as_str() {
            "UID" => uid = Some(value.to_owned()),
            "RECURRENCE-ID" => {
                rid = value.to_owned();
                recurring = true;
            }
            "RRULE" | "RDATE" => recurring = true,
            _ => {}
        }
    }
    let uid = uid.filter(|value| !value.is_empty() && value.len() <= 1024)?;
    Some((uid, rid, recurring))
}

fn same_event(block: &str, uid: &str, rid: &str) -> bool {
    series_identity(block)
        .is_some_and(|(event_uid, event_rid, _)| event_uid == uid && event_rid == rid)
}
/// EDS sometimes returns a VCALENDAR containing several instances for one UID.
/// Select the exact component before comparing its revision or sending an edit.
pub(crate) fn select_event_text(raw: &str, uid: &str, rid: &str) -> Result<String, String> {
    let mut block = String::new();
    let mut inside = false;
    let mut nested = 0usize;
    for line in raw.lines() {
        let clean = line.trim_end_matches('\r');
        if clean.eq_ignore_ascii_case("BEGIN:VEVENT") && !inside {
            inside = true;
            block.clear();
        }
        if !inside {
            continue;
        }
        block.push_str(clean);
        block.push('\n');
        let upper = clean.to_ascii_uppercase();
        if upper.starts_with("BEGIN:") && upper != "BEGIN:VEVENT" {
            nested += 1;
        } else if upper.starts_with("END:") && upper != "END:VEVENT" {
            nested = nested.saturating_sub(1);
        }
        if upper == "END:VEVENT" && nested == 0 {
            inside = false;
            if same_event(&block, uid, rid) {
                return Ok(block);
            }
        }
    }
    Err("This event no longer exists. Sync and reopen it.".into())
}
