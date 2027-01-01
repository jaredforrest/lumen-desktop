use super::*;

pub(super) fn calendar(input: &str) -> Result<String> {
    let request: Value = serde_json::from_str(input)?;
    if !["list", "load", "sync"]
        .iter()
        .any(|action| request["action"] == *action)
    {
        return Err("Unexpected fixture calendar action".into());
    }
    Ok(format!(
        "{}\n",
        json!({
            "configured": false, "events": [], "monthEvents": [], "days": [],
            "total": 0, "providers": [], "month": request["month"],
            "date": request["selectedDate"],
        })
    ))
}
pub(super) fn populated_calendar(input: &str) -> Result<String> {
    let request: Value = serde_json::from_str(input)?;
    if !["list", "load", "sync"]
        .iter()
        .any(|action| request["action"] == *action)
    {
        return Err("Review calendar rejects mutations".into());
    }
    let (month, date) = selection(&request)?;
    let prefix = &month[..7];
    let mut days = vec![2, 4, 8, 12, 18, 22, 27];
    days.push(date[8..].parse::<u32>()?);
    days.sort_unstable();
    days.dedup();
    let mut events = Vec::new();
    for day in days {
        for (slot, (title, calendar, start, end, all_day)) in [
            ("Design review", "Studio", "09:30", "10:30", false),
            ("Sketch workshop", "Studio", "10:00", "11:00", false),
            ("Lunch with Sam", "Personal", "12:30", "13:30", false),
            ("Release planning", "Studio", "14:00", "15:00", false),
            ("Focus day", "Personal", "00:00", "23:59", true),
        ]
        .into_iter()
        .enumerate()
        {
            let day = format!("{prefix}-{day:02}");
            events.push(json!({"id":format!("review-{day}-{slot}"),"title":title,"calendar":calendar,
                "calendarId":calendar,"provider":"Sample","date":day,"endDate":day,
                "startTime":start,"endTime":end,"allDay":all_day,"location":"Studio",
                "notes":"Synthetic release-review event. No personal account is connected.","editable":false}));
        }
    }
    events.push(residency(prefix));
    let selected: Vec<_> = events
        .iter()
        .filter(|event| {
            event["date"].as_str().unwrap_or("") <= date
                && event["endDate"].as_str().unwrap_or("") >= date
        })
        .cloned()
        .collect();
    Ok(format!(
        "{}\n",
        json!({"configured":true,"events":selected,"monthEvents":events,
        "total":selected.len(),"month":month,"date":date,"timezone":"Europe/London",
        "lastSuccess":format!("{date}T08:00:00Z"),"providers":[{"id":"sample","name":"Sample calendars",
            "configured":true}]})
    ))
}

fn residency(prefix: &str) -> Value {
    json!({"id":"review-residency","title":"Studio residency","calendar":"Personal",
        "calendarId":"Personal","provider":"Sample","date":format!("{prefix}-02"),
        "endDate":format!("{prefix}-05"),"startTime":"00:00","endTime":"23:59","allDay":true,"location":"Studio",
        "notes":"Synthetic multi-day event.","editable":false})
}

fn selection(request: &Value) -> Result<(&str, &str)> {
    let month = request["month"].as_str().ok_or("Missing review month")?;
    let date = request["selectedDate"]
        .as_str()
        .ok_or("Missing review date")?;
    if !month.is_ascii()
        || !date.is_ascii()
        || month.len() < 7
        || date.len() != 10
        || !date.starts_with(&month[..7])
    {
        return Err("Review calendar requires a selected date in the requested month".into());
    }
    Ok((month, date))
}
