use std::os::unix::fs::PermissionsExt;
use std::process::Command;

pub fn fixture() -> Option<(tempfile::TempDir, Command)> {
    let tags = std::env::var("LUMEN_TEST_FILE_TAGS").ok()?;
    let preview = std::env::var("LUMEN_TEST_FILE_PREVIEW").ok()?;
    let runtime = tempfile::tempdir().unwrap();
    std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_lumen-owned-preview-rust-wip"));
    command
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env("LUMEN_FILE_TAGS_BIN", tags)
        .env("LUMEN_FILE_PREVIEW_BIN", preview);
    Some((runtime, command))
}
