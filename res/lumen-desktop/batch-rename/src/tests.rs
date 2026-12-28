use super::*;
use std::os::unix::fs::MetadataExt;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("lumen-batch-rename-{}", random_token().unwrap()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn item(&self, name: &str) -> Value {
        let path = self.0.join(name);
        if !path.exists() && path.symlink_metadata().is_err() {
            std::fs::write(&path, name).unwrap();
        }
        let metadata = path.symlink_metadata().unwrap();
        json!({"path":path,"identity":{"device":metadata.dev().to_string(),"inode":metadata.ino().to_string()}})
    }
    fn request(&self, names: &[&str], mode: &str, first: &str, policy: &str) -> Value {
        json!({"action":"rename-preview","items":names.iter().map(|name|self.item(name)).collect::<Vec<_>>(),
            "rule":{"mode":mode,"first":first,"second":""},"policy":policy})
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn confirm(plans: &mut Plans, preview: &Value) -> Result<Value> {
    plans.execute(&json!({"token":preview["token"],"confirmed":true}))
}
#[test]
fn preview_is_readonly_and_confirmation_is_single_use() {
    let fixture = Fixture::new();
    let mut plans = Plans::default();
    let preview = plans
        .preview(&fixture.request(&["café.txt", "二.txt"], "prefix", "new-", "stop"))
        .unwrap();
    assert_eq!(preview["count"], 2);
    assert!(fixture.0.join("café.txt").exists());
    let result = confirm(&mut plans, &preview).unwrap();
    assert_eq!(result["ok"], true);
    assert!(fixture.0.join("new-café.txt").exists());
    assert!(fixture.0.join("new-二.txt").exists());
    assert!(confirm(&mut plans, &preview).is_err());
}
#[test]
fn conflicts_skip_without_replacing_and_destination_races_abort_all() {
    let fixture = Fixture::new();
    let mut plans = Plans::default();
    fixture.item("one");
    fixture.item("two");
    std::fs::write(fixture.0.join("new-one"), "bystander").unwrap();
    let stop = plans
        .preview(&fixture.request(&["one", "two"], "prefix", "new-", "stop"))
        .unwrap();
    assert_eq!(stop["executable"], false);
    assert!(confirm(&mut plans, &stop).is_err());
    let skip = plans
        .preview(&fixture.request(&["one", "two"], "prefix", "new-", "skip"))
        .unwrap();
    assert_eq!(
        confirm(&mut plans, &skip).unwrap()["rows"][0]["status"],
        "skipped"
    );
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("new-one")).unwrap(),
        "bystander"
    );
    std::fs::write(fixture.0.join("three"), "three").unwrap();
    let preview = plans
        .preview(&fixture.request(&["one", "three"], "prefix", "fresh-", "stop"))
        .unwrap();
    std::fs::write(fixture.0.join("fresh-three"), "late").unwrap();
    assert!(
        confirm(&mut plans, &preview)
            .unwrap_err()
            .contains("destination appeared")
    );
    assert!(fixture.0.join("one").exists());
    assert!(!fixture.0.join("fresh-one").exists());
}
#[test]
fn changed_selection_and_parent_replacement_abort_without_changes() {
    let fixture = Fixture::new();
    let mut plans = Plans::default();
    let preview = plans
        .preview(&fixture.request(&["one", "two"], "prefix", "new-", "stop"))
        .unwrap();
    std::fs::write(fixture.0.join("two"), "changed").unwrap();
    assert!(
        confirm(&mut plans, &preview)
            .unwrap_err()
            .contains("selected item changed")
    );
    assert!(fixture.0.join("one").exists());
    let preview = plans
        .preview(&fixture.request(&["one", "two"], "prefix", "new-", "stop"))
        .unwrap();
    let old = fixture.0.with_extension("old");
    std::fs::rename(&fixture.0, &old).unwrap();
    std::fs::create_dir(&fixture.0).unwrap();
    assert!(
        confirm(&mut plans, &preview)
            .unwrap_err()
            .contains("selected folder changed")
    );
    assert!(old.join("one").exists());
    std::fs::remove_dir_all(old).unwrap();
}
#[test]
fn hardlinks_symlinks_and_invalid_names_preserve_objects() {
    let fixture = Fixture::new();
    fixture.item("one");
    std::fs::hard_link(fixture.0.join("one"), fixture.0.join("two")).unwrap();
    let mut plans = Plans::default();
    let preview = plans
        .preview(&fixture.request(&["one", "two"], "prefix", "new-", "stop"))
        .unwrap();
    assert_eq!(confirm(&mut plans, &preview).unwrap()["ok"], true);
    assert_eq!(
        fixture.0.join("new-one").symlink_metadata().unwrap().ino(),
        fixture.0.join("new-two").symlink_metadata().unwrap().ino()
    );
    std::os::unix::fs::symlink("missing", fixture.0.join("link")).unwrap();
    std::fs::create_dir(fixture.0.join("folder")).unwrap();
    let preview = plans
        .preview(&fixture.request(&["link", "folder"], "prefix", "new-", "stop"))
        .unwrap();
    assert_eq!(confirm(&mut plans, &preview).unwrap()["ok"], true);
    assert!(
        fixture
            .0
            .join("new-link")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(fixture.0.join("new-folder").is_dir());
    let preview = plans
        .preview(&fixture.request(&["new-one", "new-two"], "prefix", "../", "stop"))
        .unwrap();
    assert_eq!(preview["executable"], false);
}
#[test]
fn duplicate_targets_and_bad_identity_do_not_create_authority() {
    let fixture = Fixture::new();
    let mut plans = Plans::default();
    assert_eq!(
        plans
            .preview(&fixture.request(&["a", "aa"], "replace", "a", "stop"))
            .unwrap()["executable"],
        false
    );
    let mut request = fixture.request(&["a", "aa"], "prefix", "new-", "stop");
    request["items"][1]["identity"]["inode"] = json!("18446744073709551616");
    assert!(plans.preview(&request).is_err());
    request["items"][1]["identity"]["inode"] = json!("0");
    let preview = plans.preview(&request).unwrap();
    assert_eq!(preview["executable"], false);
}
#[test]
fn expiry_cancel_case_change_and_noop() {
    let fixture = Fixture::new();
    let mut plans = Plans::default();
    let preview = plans
        .preview(&fixture.request(&["lower-one", "lower-two"], "replace", "lower", "stop"))
        .unwrap();
    assert_eq!(preview["executable"], true);
    let token = preview["token"].as_str().unwrap();
    plans.values.get_mut(token).unwrap().created = Instant::now() - Duration::from_secs(301);
    assert!(confirm(&mut plans, &preview).is_err());
    let preview = plans
        .preview(&fixture.request(&["lower-one", "lower-two"], "prefix", "new-", "stop"))
        .unwrap();
    plans.cancel(&preview["token"]);
    assert!(confirm(&mut plans, &preview).is_err());
    let mut request = fixture.request(&["lower-one", "lower-two"], "replace", "lower", "stop");
    request["rule"]["second"] = json!("LOWER");
    let preview = plans.preview(&request).unwrap();
    assert_eq!(confirm(&mut plans, &preview).unwrap()["ok"], true);
    assert!(fixture.0.join("LOWER-one").exists());
    let mut request = fixture.request(&["LOWER-one", "LOWER-two"], "replace", "absent", "stop");
    request["rule"]["second"] = json!("same");
    let preview = plans.preview(&request).unwrap();
    assert_eq!(preview["executable"], false);
    assert_eq!(preview["rows"][0]["status"], "unchanged");
}
