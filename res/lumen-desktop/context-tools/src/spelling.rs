use super::{
    HashSet, OpenOptions, OpenOptionsExt, PathBuf, PermissionsExt, ToolResult, Value, Write,
    command, fs, json, xdg,
};
pub(super) fn language(value: Option<&str>) -> ToolResult<&str> {
    match value.unwrap_or("en_GB") {
        "en_GB" => Ok("en_GB"),
        "en_US" => Ok("en_US"),
        _ => Err("Choose English (United Kingdom) or English (United States)".into()),
    }
}

pub(super) fn request_language(value: &Value) -> ToolResult<&str> {
    if value.is_null() {
        language(None)
    } else {
        language(Some(value.as_str().ok_or(
            "Choose English (United Kingdom) or English (United States)",
        )?))
    }
}

fn dictionary(locale: &str) -> ToolResult<PathBuf> {
    let folder = xdg("XDG_STATE_HOME", ".local/state")?.join("lumen-desktop/content");
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    let file = folder.join(format!("dictionary.{locale}.pws"));
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
    {
        Ok(mut output) => output
            .write_all(b"personal_ws-1.1 en 0 utf-8\n")
            .map_err(|error| error.to_string())?,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(error.to_string()),
    }
    Ok(file)
}

pub(super) fn check_spelling(text: &str, locale: &str) -> ToolResult<Value> {
    let file = dictionary(locale)?;
    let mut input = String::new();
    for line in text.lines() {
        input.push('^');
        input.push_str(line);
        input.push('\n');
    }
    input.push('\n');
    let result = command(
        "aspell",
        &[
            &format!("--lang={locale}"),
            "--encoding=utf-8",
            &format!("--personal={}", file.display()),
            "-a",
        ],
        Some(input.as_bytes()),
        8,
    )?;
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for line in String::from_utf8_lossy(&result).lines() {
        if !line.starts_with("& ") && !line.starts_with("# ") {
            continue;
        }
        let Some(word) = line.split_whitespace().nth(1) else {
            continue;
        };
        if seen.insert(word.to_owned()) {
            let suggestions: Vec<&str> = line
                .split_once(": ")
                .map(|(_, value)| value.split(", ").take(8).collect())
                .unwrap_or_default();
            rows.push(json!({"word":word,"suggestions":suggestions}));
        }
    }
    Ok(json!({"spelling":rows}))
}

pub(super) fn valid_word(word: &str) -> bool {
    word.len() <= 80
        && word.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'\'' | b'-'))
}

pub(super) fn learn(word: &str, locale: &str) -> ToolResult<Value> {
    if !valid_word(word) {
        return Err("Enter one word to learn".into());
    }
    let file = dictionary(locale)?;
    command(
        "aspell",
        &[
            &format!("--lang={locale}"),
            "--encoding=utf-8",
            &format!("--personal={}", file.display()),
            "-a",
        ],
        Some(format!("*{word}\n#\n").as_bytes()),
        5,
    )?;
    Ok(
        json!({"message":format!("Added {word} to your {} English dictionary", if locale == "en_GB" { "UK" }
                    else { "US" })}),
    )
}
