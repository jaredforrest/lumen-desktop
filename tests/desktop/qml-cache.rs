use std::{env, fs, os::unix::fs::{MetadataExt, PermissionsExt}, path::Path, process::Command, time::SystemTime};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn run(qs: &str, root: &Path, source: &Path, expected: i32) -> Result<()> {
    run_with_cache(qs, root, source, expected, &root.join("cache"))
}
fn run_with_cache(qs: &str, root: &Path, source: &Path, expected: i32, cache: &Path) -> Result<()> {
    let mut launch = Command::new("timeout");
    launch.args(["15", qs, "--no-duplicate", "--path"])
        .arg(source);
    launch.env("HOME", root.join("home")).env("XDG_RUNTIME_DIR", root.join("runtime"))
        .env("XDG_CACHE_HOME", root.join("cache")).env("QML_DISK_CACHE_PATH", cache)
        .env("XDG_CONFIG_HOME", root.join("config")).env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"));
    launch.env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QPA_PLATFORMTHEME", "").env("QT_QUICK_BACKEND", "software")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/no-session-bus")
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/no-system-bus")
        .env_remove("QML_DISABLE_DISK_CACHE").env_remove("QML_FORCE_DISK_CACHE");
    let output = launch.output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    if !output.status.success() || !text.lines().any(|s| s.trim_end().ends_with(&format!("CACHE_VALUE={expected}"))) {
        return Err(format!("Cache fixture failed for {expected}: {:?}\n{text}", output.status).into());
    }
    Ok(())
}

fn snapshot(cache: &Path) -> Result<Vec<(String, SystemTime, u64)>> {
    let utf16: Vec<u8> = "qs:@/qs/".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut files = Vec::new();
    for entry in fs::read_dir(cache)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() { continue; }
        let bytes = fs::read(entry.path())?;
        if !bytes.windows(8).any(|w| w == b"qs:@/qs/") && !bytes.windows(utf16.len()).any(|w| w == utf16) { continue; }
        let meta = entry.metadata()?;
        files.push((entry.file_name().to_string_lossy().into_owned(), meta.modified()?, meta.ino()));
    }
    files.sort();
    Ok(files)
}

fn prepare(root: &Path) -> Result<()> {
    fs::create_dir(root)?;
    for name in ["home", "runtime", "cache", "config", "data", "state", "a", "b"] {
        fs::create_dir(root.join(name))?;
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700))?;
    }
    for (name, value) in [("a", 42), ("b", 126)] {
        let source = root.join(name);
        fs::write(source.join("shell.qml"), "import QtQuick\nimport Quickshell\nShellRoot { Marker { id: marker } \
            Component.onCompleted: console.log(\"CACHE_VALUE=\"+marker.value); Timer { interval: 25; running: true; \
            onTriggered: Qt.quit() } }\n")?;
        fs::write(source.join("Marker.qml"), "import QtQml\nimport \"Values.js\" as Values\nQtObject { property int \
            value: Values.value * FixtureState.multiplier }\n")?;
        fs::write(source.join("FixtureState.qml"),
            "pragma Singleton\nimport QtQml\nQtObject { readonly property int multiplier: 1 }\n")?;
        fs::write(source.join("Values.js"), format!(".pragma library\nvar value={value};\n"))?;
    }
    Ok(())
}

fn check_reuse(qs: &str, root: &Path) -> Result<()> {
    run(qs, root, &root.join("a"), 42)?;
    let cold = snapshot(&root.join("cache"))?;
    if cold.len() < 4 { return Err(format!("Expected distinct cached QML and JS URLs, found {}", cold.len()).into()); }
    run(qs, root, &root.join("a"), 42)?;
    if snapshot(&root.join("cache"))? != cold {
        return Err("Unchanged source was compiled again instead of reusing its cache".into()); }
    Ok(())
}

fn edit_script(root: &Path) -> Result<()> {
    let script = root.join("a/Values.js");
    let stamp = fs::metadata(&script)?.modified()?;
    fs::write(&script, ".pragma library\nvar value=84;\n")?;
    fs::File::options().write(true).open(&script)?.set_times(fs::FileTimes::new().set_modified(stamp))?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let (qs, root) = (&args[1], Path::new(&args[2]));
    prepare(root)?;
    check_reuse(qs, root)?;
    edit_script(root)?;
    run(qs, root, &root.join("a"), 84)?;
    run(qs, root, &root.join("b"), 126)?;
    run(qs, root, &root.join("a"), 84)?;
    let caches = snapshot(&root.join("cache"))?;
    fs::write(root.join("cache").join(&caches[0].0), b"corrupt cache fixture")?;
    run(qs, root, &root.join("a"), 84)?;
    let unavailable = root.join("unavailable-cache");
    fs::write(&unavailable, b"not a directory")?;
    run_with_cache(qs, root, &root.join("a"), 84, &unavailable)?;
    println!("QML cache reuse, same-timestamp edits, virtual-URL isolation, corruption and unavailable-cache fallback \
        passed");
    Ok(())
}
