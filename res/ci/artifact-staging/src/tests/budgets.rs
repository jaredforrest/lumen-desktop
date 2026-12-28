use super::traversal::copy_bounded;
use super::*;
#[test]
fn budgets_fail_without_publishing_partial_snapshot() -> Result<()> {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("artifacts/case"))?;
    fs::write(f.0.join("artifacts/case/file"), "12345")?;
    for limits in [
        Limits {
            bytes: 4,
            ..Limits::default()
        },
        Limits {
            files: 0,
            ..Limits::default()
        },
        Limits {
            entries: 1,
            ..Limits::default()
        },
        Limits {
            depth: 0,
            ..Limits::default()
        },
    ] {
        let out = f.0.join("upload/backend");
        assert!(
            stage(&f.0, "artifacts/case", &out, limits)
                .unwrap_err()
                .to_string()
                .contains("budget")
        );
        assert!(!out.exists());
    }
    assert_eq!(
        fs::read_to_string(f.0.join("artifacts/case/file"))?,
        "12345"
    );
    Ok(())
}
#[test]
fn source_growth_copy_is_bounded_before_budget_error() {
    let mut source = &b"1234567890"[..];
    let mut target = Vec::new();
    assert!(copy_bounded(&mut source, &mut target, 4).is_err());
    assert_eq!(target, b"12345");
}
#[test]
fn policy_rejects_escape_and_unsupported_patterns() {
    for value in [
        "",
        "../private",
        "/artifacts/case",
        "artifacts/../secret",
        "artifacts/case/other",
        "artifacts/a?",
        "artifacts/*",
    ] {
        assert!(patterns(value).is_err(), "{value}");
    }
}
