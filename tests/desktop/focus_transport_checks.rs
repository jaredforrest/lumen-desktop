use super::{Path, PathBuf, Result, env, fs};
pub(super) fn verify_status(
    root: &Path,
    mode: &str,
    status: std::process::ExitStatus,
    log: &str,
) -> Result<()> {
    assert!(
        status.success()
            && log.contains(&format!("PASS native focus transport {mode}"))
            && !log.contains("FAIL ")
            && !log.contains("TypeError:")
            && !log.contains("ReferenceError:")
            && !log.contains("Failed to start IPC server"),
        "{mode}: {status}\n{log}"
    );
    assert!(
        !root.join("overlapping-owned-child").exists(),
        "New provider started before previous owned child was reaped"
    );
    verify_requests(root, mode)
}
pub(super) fn save_artifacts(root: &Path, mode: &str, log: &str) -> Result<()> {
    if let Ok(artifacts) = env::var("LUMEN_NATIVE_FOCUS_ARTIFACTS") {
        fs::create_dir_all(&artifacts)?;
        fs::write(PathBuf::from(&artifacts).join(format!("{mode}.log")), &log)?;
        for name in [
            "starts",
            "requests",
            "identities",
            "teardown-proc-stat.log",
            "overlapping-owned-child",
        ] {
            if root.join(name).exists() {
                fs::copy(
                    root.join(name),
                    PathBuf::from(&artifacts).join(format!("{mode}-{name}")),
                )?;
            }
        }
    }
    Ok(())
}
fn verify_requests(root: &Path, mode: &str) -> Result<()> {
    let starts = fs::read_to_string(root.join("starts"))?;
    let requests = fs::read_to_string(root.join("requests"))?;
    let pids = starts.lines().collect::<Vec<_>>();
    assert_eq!(
        pids.len(),
        if mode == "success" { 1 } else { 2 },
        "Unexpected blind provider retry"
    );
    let rows = requests.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), 2, "A request was replayed automatically");
    for (index, row) in rows.iter().enumerate() {
        let fields = row.split_whitespace().collect::<Vec<_>>();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0], pids[if mode == "success" { 0 } else { index }]);
    }
    assert_ne!(
        rows[0].split_whitespace().nth(1),
        rows[1].split_whitespace().nth(1),
        "Owned request identity reused after retirement"
    );
    for pid in pids {
        assert!(
            !PathBuf::from(format!("/proc/{pid}")).exists(),
            "Owned provider still alive after fixture exit"
        );
    }
    Ok(())
}
