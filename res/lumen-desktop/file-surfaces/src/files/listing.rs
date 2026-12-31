use super::{
    AsRawFd, Facts, OpenOptions, OpenOptionsExt, Path, PathBuf, Value, breadcrumbs, fs, home,
    json, local_path, order, rows, writable,
};
pub fn listing<I, T>(data: &Value, inspect: I, trash_items: T) -> Result<Value, String>
where
    I: Fn(&Value) -> Result<Value, String>,
    T: Fn() -> Result<Value, String>,
{
    if data["path"] == "trash:" {
        return Ok(
            json!({"path":"trash:","parent":home()?,"rows":trash_items()?,"breadcrumbs":[],"writable":false,
                    "limited":false,"unreadable":0}),
        );
    }
    let default = home()?;
    let folder = local_path(
        data["path"]
            .as_str()
            .unwrap_or_else(|| default.to_str().unwrap_or("/")),
    )?;
    let (expected, owned) = capture(data, &folder)?;
    let scan_folder = owned
        .as_ref()
        .map(|handle| PathBuf::from(format!("/proc/self/fd/{}", handle.as_raw_fd())))
        .unwrap_or_else(|| folder.clone());
    let (mut rows, limited, unreadable) = rows::scan(&folder, &scan_folder, data, &inspect)?;
    order::sort(&mut rows, data)?;
    if let (Some(expected), Some(handle)) = (expected, owned.as_ref()) {
        if Facts::from_metadata(&handle.metadata().map_err(|error| error.to_string())?) != expected
            || Facts::read(&folder).map_err(|error| error.to_string())? != expected
        {
            return Err("The selected folder changed during listing; refresh the stack".into());
        }
    }
    let mut result = json!({"path":folder,"parent":folder.parent().unwrap_or(&folder),"rows":rows,
        "limited":limited,"unreadable":unreadable,"writable":writable(&folder),"breadcrumbs":breadcrumbs(&folder)});
    if let Some(expected) = expected {
        result["folderFacts"] = json!(expected.wire());
    }
    Ok(result)
}
fn capture(data: &Value, folder: &Path) -> Result<(Option<Facts>, Option<fs::File>), String> {
    if !data["captureDirectory"].is_null() && !data["captureDirectory"].is_boolean() {
        return Err("Invalid directory capture request".into());
    }
    let expected = if data["expectedFacts"].is_null() {
        if data["captureDirectory"] == true {
            Some(Facts::read(&folder).map_err(|error| error.to_string())?)
        } else {
            None
        }
    } else {
        Some(Facts::parse(&data["expectedFacts"]).map_err(|error| error.to_string())?)
    };
    let owned = if let Some(expected) = expected {
        if Facts::read(&folder).map_err(|error| error.to_string())? != expected {
            return Err("The selected folder changed; refresh the stack".into());
        }
        let handle = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&folder)
            .map_err(|error| error.to_string())?;
        if Facts::from_metadata(&handle.metadata().map_err(|error| error.to_string())?) != expected
        {
            return Err("The selected folder changed; refresh the stack".into());
        }
        Some(handle)
    } else {
        None
    };
    Ok((expected, owned))
}
