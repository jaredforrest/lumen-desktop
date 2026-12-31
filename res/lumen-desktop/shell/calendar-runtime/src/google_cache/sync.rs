use super::*;
fn lock_settings(settings: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(settings).map_err(|_| "The calendar cache could not be written")?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(0o600)
        .open(settings.join("sync.lock"))
        .map_err(|_| "The calendar cache could not be written")?;
    // SAFETY: flock only borrows the live file descriptor for this process.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("A calendar sync is already running.".into());
    }
    Ok(lock)
}

fn update_access(updated: &mut Value, uid: &str, entry: &Value) {
    if let Some(list) = updated["calendars"].as_array_mut() {
        if let Some(item) = list.iter_mut().find(|item| item["id"] == uid) {
            item["accessRole"] = entry["accessRole"].clone();
        }
    }
}
fn fetch_warning(reason: FetchError) -> &'static str {
    match reason {
        FetchError::Temporary => {
            "Google Calendar is temporarily unavailable. Saved events were kept."
        }
        FetchError::Authentication => "Google Calendar needs sign-in. Saved events were kept.",
        FetchError::Other(_) => {
            "A Google calendar could not sync. Its previous download was retained."
        }
    }
}
pub(super) fn sync_month_with<D, L>(
    root: &Path,
    month: NaiveDate,
    discover: D,
    mut load: L,
) -> Result<(), String>
where
    D: FnOnce() -> Result<Value, String>,
    L: FnMut(&str) -> Result<Value, FetchError>,
{
    let settings = root.join("google-settings");
    let discovered = discover()?;
    let manifest = refresh_manifest(&settings, discovered)?;
    let calendars = manifest["calendars"]
        .as_array()
        .ok_or("Invalid calendar source list")?;
    if !manifest["accounts"]
        .as_array()
        .is_some_and(|items| !items.is_empty())
    {
        return Ok(());
    }
    if manifest["pendingDiscovery"] == true && calendars.is_empty() {
        return Err(
            "Google is connected. Waiting for calendar discovery; try Sync Now shortly.".into(),
        );
    }
    let _lock = lock_settings(&settings)?;
    let directory = metadata_dir(&settings);
    let file = month_file(root, month);
    let previous = read_json(&file, json!({"calendars":{}}));
    let old_status = cached_status(&settings);
    let (result, updated, errors, categories) =
        download(month, &manifest, calendars, &previous, &mut load);
    if serde_json::to_vec(&result).is_ok_and(|encoded| encoded.len() as u64 > MAX_RESPONSE) {
        return Err(
            "This month exceeds the supported cache size. Previous events were kept.".into(),
        );
    }
    private_write(&file, &result)?;
    if generation(&sources(&settings))
        == directory.file_name().unwrap_or_default().to_string_lossy()
    {
        private_write(&source_file(&settings), &updated)?;
    }
    write_status(&directory, &old_status, errors, categories)
}

type Categories = std::collections::BTreeSet<&'static str>;

fn download(
    month: NaiveDate,
    manifest: &Value,
    calendars: &[Value],
    previous: &Value,
    mut load: impl FnMut(&str) -> Result<Value, FetchError>,
) -> (Value, Value, Vec<&'static str>, Categories) {
    let mut result = json!({"calendars":{},"month":month.to_string()});
    let mut updated = manifest.clone();
    let mut errors = Vec::new();
    let mut categories = std::collections::BTreeSet::new();
    for calendar in calendars {
        let Some(uid) = calendar["id"].as_str() else {
            continue;
        };
        match load(uid) {
            Ok(loaded) => {
                let mut entry = calendar.clone();
                entry["accessRole"] = loaded["accessRole"].clone();
                entry["events"] = loaded["events"].clone();
                result["calendars"][uid] = entry.clone();
                update_access(&mut updated, uid, &entry);
                if loaded["online"] != true {
                    categories.insert("offline");
                    errors.push(
                        "Google is offline or still syncing; displaying calendar service cache.",
                    );
                }
            }
            Err(reason) => {
                categories.insert(reason.category());
                errors.push(fetch_warning(reason));
                if !previous["calendars"][uid].is_null() {
                    result["calendars"][uid] = previous["calendars"][uid].clone();
                }
            }
        }
    }
    (result, updated, errors, categories)
}

fn write_status(
    directory: &Path,
    old_status: &Value,
    mut errors: Vec<&'static str>,
    categories: Categories,
) -> Result<(), String> {
    let last_success = if errors.is_empty() {
        Utc::now().to_rfc3339()
    } else {
        old_status["lastSuccess"].as_str().unwrap_or("").to_owned()
    };
    errors.sort_unstable();
    errors.dedup();
    private_write(
        &directory.join("status.json"),
        &json!({"lastSuccess":last_success,"error":errors.join("; "),"categories":categories}),
    )?;
    if errors.is_empty() {
        Ok(())
    } else {
        Err(
            "Some Google calendars are offline or still syncing. Cached events are available."
                .into(),
        )
    }
}

// The parent stops the provider at 100s. Reserve 15s for cache writes
// and exit, and stop scheduling retries 15s before the read deadline.
pub(super) fn retry_reads(
    remote: bool,
    start: Instant,
    mut sleep: impl FnMut(Duration),
    mut fetch: impl FnMut(&str, Option<Instant>) -> Result<Value, FetchError>,
) -> impl FnMut(&str) -> Result<Value, FetchError> {
    let read_deadline = start + Duration::from_secs(85);
    let retry_cutoff = start + Duration::from_secs(70);
    move |uid| {
        if !remote {
            return fetch(uid, None);
        }
        if Instant::now() >= read_deadline {
            return Err(FetchError::Temporary);
        }
        let mut result = fetch(uid, Some(read_deadline));
        for delay in [Duration::from_millis(250), Duration::from_secs(1)] {
            if !matches!(result, Err(FetchError::Temporary))
                || Instant::now() + delay >= retry_cutoff
            {
                break;
            }
            sleep(delay);
            let now = Instant::now();
            if now >= retry_cutoff {
                break;
            }
            result = fetch(uid, Some(read_deadline.min(now + Duration::from_secs(15))));
        }
        result
    }
}

pub fn sync_month(root: &Path, month: NaiveDate, refresh_remote: bool) -> Result<(), String> {
    #[cfg(feature = "color")]
    let tz = std::env::var("LUMEN_CALENDAR_TIMEZONE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(chrono_tz::Europe::London);
    #[cfg(not(feature = "color"))]
    let tz = chrono_tz::Europe::London;
    let load = retry_reads(
        refresh_remote,
        Instant::now(),
        std::thread::sleep,
        |uid, deadline| eds::fetch(uid, month, tz, refresh_remote, deadline),
    );
    sync_month_with(root, month, eds::discover, load)
}
