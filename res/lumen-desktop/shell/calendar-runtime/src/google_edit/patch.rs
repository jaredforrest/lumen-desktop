use super::{Tz, Value, fields, fold, property, unfolded};
fn recurrence_header(lines: &[String], generated_rid: Option<&str>) -> Result<String, String> {
    let mut recurrence_header = String::new();
    if let Some(rid) = generated_rid {
        if ![8, 15, 16].contains(&rid.len())
            || !rid
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'T' || byte == b'Z')
        {
            return Err("Invalid recurrence identity".into());
        }
        let header = lines
            .iter()
            .find(|line| property(line).eq_ignore_ascii_case("DTSTART"))
            .and_then(|line| line.split_once(':').map(|(head, _)| head))
            .ok_or("Missing event start")?;
        recurrence_header = header.replacen("DTSTART", "RECURRENCE-ID", 1);
    }
    Ok(recurrence_header)
}

fn replaced(line: &str, generated: bool) -> bool {
    let key = property(&line).to_ascii_uppercase();
    [
        "SUMMARY",
        "DESCRIPTION",
        "LOCATION",
        "DTSTART",
        "DTEND",
        "DURATION",
        "DTSTAMP",
    ]
    .contains(&key.as_str())
        || (generated
            && ["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"].contains(&key.as_str()))
}
/// Patch a VEVENT, preserving unrecognized properties and nested VALARMs.
/// When editing a generated recurrence, turn the series master into one
/// instance and carry its original recurrence timezone into RECURRENCE-ID.
pub fn patch_event(
    original: &str,
    value: &Value,
    tz: Tz,
    generated_rid: Option<&str>,
) -> Result<String, String> {
    let fields = fields(value, tz)?;
    let lines = unfolded(original);
    let recurrence_header = recurrence_header(&lines, generated_rid)?;
    let mut output = String::new();
    let mut in_event = false;
    let mut nested = 0usize;
    let mut ended = false;
    for line in lines {
        let upper = line.to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            output.push_str(&fold(&line));
            continue;
        }
        if !in_event {
            continue;
        }
        if upper == "END:VEVENT" && nested == 0 {
            if let Some(rid) = generated_rid {
                output.push_str(&fold(&format!("{recurrence_header}:{rid}")));
            }
            for field in &fields {
                output.push_str(&fold(field));
            }
            output.push_str(&fold("END:VEVENT"));
            ended = true;
            break;
        }
        if upper.starts_with("BEGIN:") {
            nested += 1;
            output.push_str(&fold(&line));
            continue;
        }
        if upper.starts_with("END:") {
            nested = nested.saturating_sub(1);
            output.push_str(&fold(&line));
            continue;
        }
        if nested == 0 && replaced(&line, generated_rid.is_some()) {
            continue;
        }
        output.push_str(&fold(&line));
    }
    if !ended {
        return Err("This event no longer exists. Sync and reopen it.".into());
    }
    Ok(output)
}
