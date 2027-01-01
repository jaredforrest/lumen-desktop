use super::{MetadataExt, Path, PathBuf, Result, env, fs, write_atomic};
fn gimp_running() -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|c| c.is_ascii_digit())
        {
            continue;
        }
        let path = entry.path();
        // SAFETY: geteuid takes no arguments and identifies the effective owner for this scan.
        if !fs::metadata(&path).is_ok_and(|m| m.uid() == unsafe { libc::geteuid() }) {
            continue;
        }
        if fs::read_link(path.join("exe"))
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
            .is_some_and(|name| name.trim_start_matches('.').starts_with("gimp"))
        {
            return true;
        }
    }
    false
}

pub(super) fn gimp_line(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(rest) = trimmed.strip_prefix("(theme-color-scheme") else {
        return false;
    };
    let Some(rest) = rest.strip_suffix(')') else {
        return false;
    };
    rest.chars().next().is_some_and(char::is_whitespace)
        && ["light", "dark", "gray", "system"].contains(&rest.trim())
}

pub(super) fn gimp(config: &Path, args: &[String]) -> Result<()> {
    if args
        .iter()
        .any(|arg| ["--help", "--version", "-v", "--dump-gimprc"].contains(&arg.as_str()))
        || gimp_running()
    {
        return Ok(());
    }
    let mut path = env::var_os("GIMP3_DIRECTORY")
        .map(PathBuf::from)
        .unwrap_or_else(|| config.join("GIMP/3.2"))
        .join("gimprc");
    for (index, arg) in args.iter().enumerate() {
        if let Some(value) = arg.strip_prefix("--gimprc=") {
            path = PathBuf::from(value);
        } else if ["--gimprc", "-g"].contains(&arg.as_str()) {
            if let Some(value) = args.get(index + 1) {
                path = PathBuf::from(value);
            }
        }
    }
    let original = if path.exists() {
        fs::read_to_string(&path).map_err(|e| e.to_string())?
    } else {
        String::new()
    };
    let mut lines = Vec::new();
    for line in original.split_inclusive('\n') {
        if gimp_line(line) {
            lines.push(format!(
                "(theme-color-scheme system){}",
                if line.ends_with('\n') { "\n" } else { "" }
            ));
        } else {
            lines.push(line.to_owned());
        }
    }
    let mut text = lines.concat();
    if text == original && !text.contains("(theme-color-scheme system)") {
        text = format!("{}\n(theme-color-scheme system)\n", original.trim_end());
    }
    if text != original {
        write_atomic(&path, text.as_bytes())?;
    }
    Ok(())
}
