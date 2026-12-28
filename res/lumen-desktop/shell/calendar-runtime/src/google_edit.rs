//! Validated iCalendar patches that preserve EDS revision and alarm properties.
use chrono::{DateTime, Duration, LocalResult, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde_json::Value;

fn text(value: &Value, key: &str, maximum: usize) -> Result<String, String> {
    let value = value[key].as_str().unwrap_or("");
    if value.chars().count() > maximum || value.contains('\0') {
        return Err(if key == "title" {
            "Enter an event title of at most 1,000 characters."
        } else {
            "Use at most 8,000 characters for notes and 1,000 for location."
        }
        .into());
    }
    Ok(value.to_owned())
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

fn utc_value(local: &str, tz: Tz) -> Result<DateTime<Utc>, String> {
    if local.len() != 16 || local.as_bytes().get(10) != Some(&b'T') {
        return Err("Enter valid start and end dates/times, with the end after the start.".into());
    }
    let value = NaiveDateTime::parse_from_str(local, "%Y-%m-%dT%H:%M")
        .map_err(|_| "Enter valid start and end dates/times, with the end after the start.")?;
    match tz.from_local_datetime(&value) {
        LocalResult::Single(value)=>Ok(value.with_timezone(&Utc)),
        _=>Err("This time falls within a daylight-saving clock change. Set it in Google Calendar instead.".into())
    }
}

fn fields(value: &Value, tz: Tz) -> Result<Vec<String>, String> {
    let title = text(value, "title", 1000)?;
    if title.trim().is_empty() {
        return Err("Enter an event title of at most 1,000 characters.".into());
    }
    let notes = text(value, "notes", 8000)?;
    let location = text(value, "location", 1000)?;
    let (start, end) = if value["allDay"] == true {
        let start = crate::parse_day(value["start"].as_str().unwrap_or(""))
            .map_err(|_| "Enter valid start and end dates/times, with the end after the start.")?;
        let end = crate::parse_day(value["end"].as_str().unwrap_or(""))
            .map_err(|_| "Enter valid start and end dates/times, with the end after the start.")?
            .checked_add_signed(Duration::days(1))
            .ok_or("Invalid end date")?;
        if end <= start {
            return Err(
                "Enter valid start and end dates/times, with the end after the start.".into(),
            );
        }
        (
            format!("DTSTART;VALUE=DATE:{}", start.format("%Y%m%d")),
            format!("DTEND;VALUE=DATE:{}", end.format("%Y%m%d")),
        )
    } else {
        let start = utc_value(value["start"].as_str().unwrap_or(""), tz)?;
        let end = utc_value(value["end"].as_str().unwrap_or(""), tz)?;
        if end <= start {
            return Err(
                "Enter valid start and end dates/times, with the end after the start.".into(),
            );
        }
        (
            format!("DTSTART:{}", start.format("%Y%m%dT%H%M%SZ")),
            format!("DTEND:{}", end.format("%Y%m%dT%H%M%SZ")),
        )
    };
    Ok(vec![
        format!("SUMMARY:{}", escape(title.trim())),
        format!("DESCRIPTION:{}", escape(&notes)),
        format!("LOCATION:{}", escape(&location)),
        start,
        end,
        format!("DTSTAMP:{}", Utc::now().format("%Y%m%dT%H%M%SZ")),
    ])
}

fn fold(line: &str) -> String {
    let mut result = String::new();
    let mut width = 0;
    for character in line.chars() {
        if width + character.len_utf8() > 75 {
            result.push_str("\r\n ");
            width = 1;
        }
        result.push(character);
        width += character.len_utf8();
    }
    result.push_str("\r\n");
    result
}

fn unfolded(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&line[1..]);
        } else {
            lines.push(line.to_owned());
        }
    }
    lines
}

fn property(line: &str) -> &str {
    line.split_once(':')
        .map_or("", |(head, _)| head.split(';').next().unwrap_or(""))
}

mod patch;
pub use patch::patch_event;

pub fn create_event(
    operation_id: &str,
    uid_suffix: &str,
    value: &Value,
    tz: Tz,
) -> Result<String, String> {
    if operation_id.len() != 32
        || !operation_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("The create request is missing its operation identifier.".into());
    }
    if uid_suffix.is_empty()
        || !uid_suffix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'@'))
    {
        return Err("Invalid event UID suffix".into());
    }
    let raw = format!("BEGIN:VEVENT\nUID:{operation_id}{uid_suffix}\nEND:VEVENT\n");
    patch_event(&raw, value, tz, None)
}

#[cfg(test)]
mod tests;
