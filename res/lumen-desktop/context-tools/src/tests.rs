use super::*;
use export::file_facts;
use spelling::{language, valid_word};
static CACHE_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn detectors_only_report_actions() {
    let actions =
        detectors("https://example.org. x@example.org 2026-10-08 2026-02-31 +1 (415) 555-1234")
            .unwrap();
    let uris: Vec<&str> = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["uri"].as_str())
        .collect();
    assert_eq!(
        uris,
        [
            "https://example.org",
            "mailto:x@example.org",
            "tel:+14155551234",
            ""
        ]
    );
    assert!(
        actions["actions"][3]["label"]
            .as_str()
            .unwrap()
            .contains("October 08")
    );
}
#[test]
fn rejects_protocol_commands_as_words() {
    for word in ["test\n#", "*learn", "two words", "/tmp/file", ""] {
        assert!(!valid_word(word));
    }
}
#[test]
fn subject_file_must_be_owned_cache_entry() {
    let _guard = CACHE_ENV.lock().unwrap();
    let root = temporary("subject-test").unwrap();
    let cache = root.join("lumen-desktop/subjects");
    fs::create_dir_all(&cache).unwrap();
    let outside = root.join(format!("{}.png", "a".repeat(32)));
    fs::write(&outside, b"test").unwrap();
    unsafe {
        env::set_var("XDG_CACHE_HOME", &root);
    }
    assert!(subject_source(outside.to_str().unwrap()).is_err());
    let link = cache.join(outside.file_name().unwrap());
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    assert!(subject_source(link.to_str().unwrap()).is_err());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn locale_and_subject_export_preserve_explicit_choices() {
    assert_eq!(language(None).unwrap(), "en_GB");
    assert_eq!(language(Some("en_US")).unwrap(), "en_US");
    assert!(request_language(&json!(false)).is_err());
    let _guard = CACHE_ENV.lock().unwrap();
    let root = temporary("subject-export-test").unwrap();
    let cache = root.join("lumen-desktop/subjects");
    fs::create_dir_all(&cache).unwrap();
    unsafe {
        env::set_var("XDG_CACHE_HOME", &root);
    }
    let source = cache.join(format!("{}.png", "b".repeat(32)));
    fs::write(&source, b"new PNG").unwrap();
    let facts = json!(file_facts(&fs::metadata(&source).unwrap()).map(|part| part.to_string()));
    let destination = root.join("output.png");
    fs::write(&destination, b"previous PNG").unwrap();
    assert!(
        save_subject(
            source.to_str().unwrap(),
            destination.to_str().unwrap(),
            false,
            &facts
        )
        .is_err()
    );
    assert_eq!(fs::read(&destination).unwrap(), b"previous PNG");
    save_subject(
        source.to_str().unwrap(),
        destination.to_str().unwrap(),
        true,
        &facts,
    )
    .unwrap();
    assert_eq!(fs::read(&destination).unwrap(), b"new PNG");
    assert!(
        save_subject(
            source.to_str().unwrap(),
            destination.to_str().unwrap(),
            true,
            &json!(vec!["0"; 6])
        )
        .is_err()
    );
    assert_eq!(fs::read(&destination).unwrap(), b"new PNG");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn word_boundaries() {
    assert!(valid_word(&"a".repeat(80)));
    assert!(!valid_word(&"b".repeat(81)));
    assert!(!valid_word("-no"));
    assert!(!valid_word("é"));
    assert!(valid_word("you'll"));
}
