use super::{
    BTreeSet, Calendar, FromStr, MAX_BYTES, MAX_FILES, MAX_OCCURRENCES, NaiveDate, OpenOptions,
    OpenOptionsExt, Path, PathBuf, Read, Tz, Value, bounded, fs, icloud_events, json, push_warning,
};
fn metadata_name(folder: &Path) -> String {
    let path = folder.join("displayname");
    read_regular(&path, 4095)
        .map(|name| bounded(Some(name.trim()), 200, ""))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "iCloud Calendar".into())
}

fn read_regular(path: &Path, maximum: u64) -> Option<String> {
    // Keep the no-follow check on the opened descriptor so a replaced leaf
    // cannot redirect the reader between metadata inspection and reading.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > maximum {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(maximum + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > maximum {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn read_calendar(path: &Path, warnings: &mut Vec<String>) -> Option<Calendar> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return None;
    };
    if !meta.file_type().is_file() || meta.len() > MAX_BYTES {
        push_warning(warnings, "An oversized or linked calendar file was skipped");
        return None;
    }
    let Some(raw) = read_regular(path, MAX_BYTES) else {
        push_warning(warnings, "An unreadable calendar event was skipped");
        return None;
    };
    let Ok(calendar) = Calendar::from_str(&raw) else {
        push_warning(warnings, "An unreadable calendar event was skipped");
        return None;
    };
    Some(calendar)
}
fn sorted_paths(folder: &Path, only_events: bool) -> Vec<PathBuf> {
    let mut paths = fs::read_dir(folder)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !only_events || path.extension().is_some_and(|extension| extension == "ics"))
        .collect::<Vec<_>>();
    paths.sort();
    paths
}
/// Reads only the dedicated one-level iCloud mirror. No symlinks are followed.
pub fn read_icloud(root: &Path, selected: NaiveDate, month: NaiveDate, tz: Tz) -> Value {
    let mirror = root.join("icloud");
    let Some(range) = super::MonthRange::new(month, tz) else {
        return report(
            selected,
            Vec::new(),
            BTreeSet::new(),
            vec!["Invalid calendar month".into()],
        );
    };
    let mut events = icloud_events::Events::default();
    let mut files = 0;
    if fs::symlink_metadata(&mirror).is_ok_and(|meta| meta.file_type().is_dir()) {
        'folders: for folder in sorted_paths(&mirror, false) {
            if !fs::symlink_metadata(&folder).is_ok_and(|meta| meta.file_type().is_dir()) {
                continue;
            }
            let name = metadata_name(&folder);
            for path in sorted_paths(&folder, true) {
                files += 1;
                if files > MAX_FILES {
                    push_warning(
                        &mut events.warnings,
                        "Only the first 10,000 event files were read",
                    );
                    break 'folders;
                }
                let Some(calendar) = read_calendar(&path, &mut events.warnings) else {
                    continue;
                };
                icloud_events::event_rows(
                    &calendar,
                    icloud_events::EventFile {
                        path: &path,
                        mirror: &mirror,
                        name: &name,
                    },
                    range,
                    &mut events,
                );
                if events.occurrences > MAX_OCCURRENCES {
                    break 'folders;
                }
            }
        }
    }

    report(selected, events.rows, events.marks, events.warnings)
}
fn report(
    selected: NaiveDate,
    mut rows: Vec<Value>,
    marks: BTreeSet<String>,
    warnings: Vec<String>,
) -> Value {
    rows.sort_by(|a, b| {
        let a_day = a["allDay"] == true;
        let b_day = b["allDay"] == true;
        b_day
            .cmp(&a_day)
            .then_with(|| {
                a["start"]
                    .as_f64()
                    .unwrap_or(0.0)
                    .total_cmp(&b["start"].as_f64().unwrap_or(0.0))
            })
            .then_with(|| a["title"].as_str().cmp(&b["title"].as_str()))
    });
    let chosen = selected.to_string();
    let selected_rows = rows
        .iter()
        .filter(|row| {
            row["date"]
                .as_str()
                .is_some_and(|start| start <= chosen.as_str())
                && row["endDate"]
                    .as_str()
                    .is_some_and(|end| end >= chosen.as_str())
        })
        .take(100)
        .cloned()
        .collect::<Vec<_>>();
    let total = rows
        .iter()
        .filter(|row| {
            row["date"]
                .as_str()
                .is_some_and(|start| start <= chosen.as_str())
                && row["endDate"]
                    .as_str()
                    .is_some_and(|end| end >= chosen.as_str())
        })
        .count();
    json!({"events":selected_rows,"total":total,"monthEvents":rows,"days":marks.into_iter().collect::<Vec<_>>(),
            "warning":warnings.join("; ")})
}
