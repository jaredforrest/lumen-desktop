use super::{Path, env, fs};
const PREFIX: [&str; 5] = ["-p", "/test/shell", "ipc", "call", "desktop"];

pub(super) fn stub() {
    let log = env::var("FOLDER_HANDOFF_LOG").expect("log path");
    let args = env::args().skip(1).collect::<Vec<_>>();
    let mut record = args.join("\0");
    record.push('\n');
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(log)
        .expect("open log")
        .write_all(record.as_bytes())
        .expect("write log");
    std::process::exit(
        env::var("FOLDER_HANDOFF_EXIT")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0),
    );
}

pub(super) fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(*byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

pub(super) fn expected(action: &str, path: &Path) -> Vec<String> {
    PREFIX
        .iter()
        .copied()
        .chain([action, path.to_str().unwrap()])
        .map(str::to_owned)
        .collect()
}
