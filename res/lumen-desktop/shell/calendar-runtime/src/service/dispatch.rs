use super::{
    Datelike, Duration, Instant, NaiveDate, Options, Path, Value, google_cache, google_mutation,
    json, parse_day, read_status, start_sync, view_events, wait_sync,
};
fn selection(request: &Value) -> Result<(NaiveDate, NaiveDate), String> {
    if !request.is_object() {
        return Err("Calendar request must be an object".into());
    }
    let selected = parse_day(request["selectedDate"].as_str().unwrap_or(""))?;
    let month = if let Some(value) = request["month"].as_str() {
        parse_day(value)?
    } else {
        selected.with_day(1).ok_or("Invalid calendar month")?
    };
    let month = month.with_day(1).ok_or("Invalid calendar month")?;
    if selected.year() != month.year() || selected.month() != month.month() {
        return Err("Selected date must be in the displayed month".into());
    }
    Ok((selected, month))
}
fn load(root: &Path, month: NaiveDate) -> Value {
    let fresh = read_status(root, true);
    let mut error = fresh["syncError"].as_str().unwrap_or("").to_owned();
    if fresh["providers"][1]["configured"] == true {
        if let Err(problem) = google_cache::sync_month(root, month, false) {
            error = problem;
        }
    }
    let mut status = read_status(root, false);
    status["syncError"] = json!(error);
    status
}
fn sync(options: &Options<'_>, month: NaiveDate) -> Value {
    let root = options.root;
    let fresh = read_status(root, true);
    let mut errors = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(100);
    let mut running = Vec::new();
    for provider in fresh["providers"].as_array().into_iter().flatten() {
        if provider["configured"] == true {
            let id = provider["id"].as_str().unwrap_or("");
            let name = provider["name"].as_str().unwrap_or("Calendar").to_owned();
            match start_sync(options.command_prefix, id, month) {
                Ok(child) => running.push((name, child)),
                Err(_) => errors.push(format!(
                    "{name} sync failed. Previously downloaded events remain available."
                )),
            }
        }
    }
    for (name, mut child) in running {
        if wait_sync(&mut child, deadline).is_err() {
            errors.push(format!(
                "{name} sync failed. Previously downloaded events remain available."
            ));
        }
    }
    let mut status = read_status(root, false);
    // Provider stderr stays isolated, including native library output.
    let google = &status["providers"][1];
    if google["configured"] == true && google["syncError"] != "" {
        for category in google["categories"].as_array().into_iter().flatten() {
            eprintln!("calendar-backend stage=calendar-fetch category={category}");
        }
    }
    if status["syncError"].as_str().unwrap_or("").is_empty() {
        status["syncError"] = json!(errors.join("; "));
    }
    status
}
pub fn handle(request: &Value, options: &Options<'_>) -> Result<Value, String> {
    let (selected, month) = selection(request)?;
    let root = options.root;
    let mut mutation = json!({});
    let result = match request["action"].as_str().unwrap_or("list") {
        "list" => read_status(root, false),
        "load" => load(root, month),
        "sync" => sync(options, month),
        "create" | "update" | "delete" => {
            mutation =
                google_mutation::mutate(root, request, options.uid_suffix, options.timezone)?;
            read_status(root, false)
        }
        _ => return Err("Unknown calendar action".into()),
    };
    finish(result, mutation, options, selected, month)
}
fn finish(
    mut result: Value,
    mut mutation: Value,
    options: &Options<'_>,
    selected: NaiveDate,
    month: NaiveDate,
) -> Result<Value, String> {
    let root = options.root;
    match view_events(root, selected, month, options.timezone) {
        Ok(view) => {
            if let Some(values) = view.as_object() {
                for (key, value) in values {
                    result[key] = value.clone();
                }
            }
        }
        Err(problem) if mutation["mutationSuccess"] == true => {
            for (key, value) in
                json!({"events":[],"monthEvents":[],"total":0,"days":[],"warning":""})
                    .as_object()
                    .unwrap()
            {
                result[key] = value.clone();
            }
            mutation["mutationWarning"] = json!(
                "The calendar service saved the change, but the local view could not refresh. Sync again."
            );
            let _ = problem;
        }
        Err(problem) => return Err(problem),
    }
    if let Some(values) = mutation.as_object() {
        for (key, value) in values {
            result[key] = value.clone();
        }
    }
    result["timezone"] = json!(options.timezone.name());
    result["date"] = json!(selected.to_string());
    result["month"] = json!(month.to_string());
    Ok(result)
}
