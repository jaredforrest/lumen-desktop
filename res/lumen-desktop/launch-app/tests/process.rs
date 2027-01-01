use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn mock_program(args: &[String]) {
    let mut record = File::create(env::var("LUMEN_LAUNCH_TEST_RECORD").unwrap()).unwrap();
    writeln!(record, "{}", env::current_dir().unwrap().display()).unwrap();
    writeln!(
        record,
        "{}",
        env::var("LUMEN_LAUNCH_TEST_SENTINEL").unwrap()
    )
    .unwrap();
    for arg in args {
        writeln!(record, "{arg}").unwrap();
    }
    let code = env::var("LUMEN_LAUNCH_TEST_EXIT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    std::process::exit(code);
}

fn rows(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn test_process() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("lumen-launch-app-{}-{unique}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let mock = env::current_exe().unwrap();
    symlink(&mock, root.join("systemd-run")).unwrap();
    let helper = env!("CARGO_BIN_EXE_lumen-launch-app");
    let literal = [
        "literal command",
        "space value",
        "$HOME",
        "${PATH}",
        "$(touch should-not-exist)",
        ";",
        "--flag",
    ];

    let scoped = scoped_launch(helper, &root, &literal);
    direct_launch(helper, &root, &mock, &literal);
    failed_launch(helper, &root, &mock, &scoped);
    fs::remove_dir_all(root).unwrap();
}

fn launch_stub(helper: &str, root: &Path, record: &Path, scopes: &str) -> Command {
    let mut stub = Command::new(helper);
    stub.current_dir(root)
        .env("PATH", root)
        .env("LUMEN_LAUNCH_SCOPES", scopes)
        .env("LUMEN_LAUNCH_TEST_MODE", "stub")
        .env("LUMEN_LAUNCH_TEST_SENTINEL", "preserved value")
        .env("LUMEN_LAUNCH_TEST_RECORD", record);
    stub
}

fn scoped_launch(helper: &str, root: &Path, literal: &[&str]) -> Vec<String> {
    let scope_record = root.join("scope-record");
    let scoped = launch_stub(helper, root, &scope_record, "1")
        .arg("--")
        .args(literal)
        .output()
        .unwrap();
    assert!(
        scoped.status.success(),
        "{}",
        String::from_utf8_lossy(&scoped.stderr)
    );
    let scoped = rows(&scope_record);
    assert_eq!(scoped[0], root.display().to_string());
    assert_eq!(scoped[1], "preserved value");
    assert_eq!(
        &scoped[2..7],
        [
            "--user",
            "--scope",
            "--collect",
            "--quiet",
            "--expand-environment=no"
        ]
    );
    let unit = scoped[7].strip_prefix("--unit=app-lumen-desktop-").unwrap();
    assert_eq!(unit.len(), 32);
    assert!(unit.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(scoped[8], "--");
    assert_eq!(&scoped[9..], literal);
    assert!(!root.join("should-not-exist").exists());

    scoped
}
fn direct_launch(helper: &str, root: &Path, mock: &Path, literal: &[&str]) {
    let direct_record = root.join("direct-record");
    let direct = launch_stub(helper, root, &direct_record, "0")
        .arg(mock)
        .args(literal)
        .output()
        .unwrap();
    assert!(direct.status.success());
    let direct = rows(&direct_record);
    assert_eq!(direct[0], root.display().to_string());
    assert_eq!(direct[1], "preserved value");
    assert_eq!(&direct[2..], literal);

    let missing = Command::new(helper)
        .env("PATH", root)
        .env("LUMEN_LAUNCH_SCOPES", "0")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
}
fn failed_launch(helper: &str, root: &Path, mock: &Path, scoped: &[String]) {
    let failed_record = root.join("failed-record");
    let failed = launch_stub(helper, root, &failed_record, "1")
        .arg(mock)
        .env("LUMEN_LAUNCH_TEST_EXIT", "19")
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(19));
    assert!(failed.stderr.is_empty());
    let failed = rows(&failed_record);
    assert_eq!(&failed[2..7], &scoped[2..7]);
    assert_eq!(failed[8], "--");
    assert_eq!(failed[9], mock.display().to_string());
}
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if env::var("LUMEN_LAUNCH_TEST_MODE").as_deref() == Ok("stub") {
        mock_program(&args);
    } else {
        test_process();
    }
}
