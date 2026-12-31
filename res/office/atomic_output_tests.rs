use super::*;
use std::os::unix::fs::{symlink, FileTypeExt, PermissionsExt};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("lumen-output-test-{}-{}", std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).unwrap(); Self(path)
    }
    fn path(&self, name: &str) -> PathBuf { self.0.join(name) }
}
impl Drop for Fixture { fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); } }
#[test]
fn fifo_parent_probe() {
    if let Some(parent)=std::env::var_os("LUMEN_ATOMIC_FIFO_PROBE") {
        assert!(fs::symlink_metadata(&parent).unwrap().file_type().is_fifo());
        assert!(publish(&PathBuf::from(parent).join("copy"),b"copy").is_err());
    }
    if let Some(path)=std::env::var_os("LUMEN_CAPTURE_FIFO_PROBE") {
        assert!(fs::symlink_metadata(&path).unwrap().file_type().is_fifo());
        assert!(super::super::capture_output(&PathBuf::from(path)).is_err());
    }
}
#[test]
fn fifo_parent_is_rejected_without_blocking() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let root=Fixture::new();let fifo=root.path("fifo");
    assert!(Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    let name=format!("{}::fifo_parent_probe",module_path!().split_once("::").unwrap().1);
    for variable in ["LUMEN_ATOMIC_FIFO_PROBE","LUMEN_CAPTURE_FIFO_PROBE"] {
        let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact",&name]).env(variable,
            &fifo).stdout(Stdio::null()).spawn().unwrap();
        let deadline=Instant::now()+Duration::from_secs(2);
        loop {
            if let Some(status)=child.try_wait().unwrap(){assert!(status.success());break;}
            if Instant::now()>=deadline { child.kill().unwrap();child.wait().unwrap();
                assert!(Instant::now()<deadline,"Opening an unsupported output path blocked"); }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
#[test]
fn old_staging_hardlinks_and_symlinks_remain_untouched() {
    let root=Fixture::new(); let original=root.path("original"); fs::write(&original,b"original").unwrap();
    for (index, suffix) in [".tmp", ".sctmp", ".saving"].iter().enumerate() {
        let target=root.path(&format!("copy-{index}.doc")); let alias=root.path(&format!("copy-{index}.doc{suffix}"));
        fs::hard_link(&original,&alias).unwrap(); publish(&target,b"copy").unwrap();
        assert_eq!(fs::read(&original).unwrap(),b"original"); assert_eq!(fs::read(&alias).unwrap(),b"original");
        assert_eq!(fs::read(&target).unwrap(),b"copy");
    }
    let target=root.path("symlink-copy"); let alias=root.path("symlink-copy.tmp");symlink(&original,&alias).unwrap();
    publish(&target,b"copy").unwrap();assert_eq!(fs::read(&original).unwrap(),b"original");
    assert!(fs::symlink_metadata(alias).unwrap().file_type().is_symlink());
}
#[test]
fn destination_hardlink_replacement_does_not_modify_original() {
    let root=Fixture::new();let original=root.path("original");let target=root.path("copy");
    fs::write(&original,b"original").unwrap();fs::hard_link(&original,&target).unwrap();
    publish(&target,b"copy").unwrap();assert_eq!(fs::read(&original).unwrap(),b"original");
    assert_eq!(fs::read(&target).unwrap(),b"copy");
}
#[test]
fn parent_retarget_is_refused_and_owned_staging_is_cleaned() {
    let root=Fixture::new();let first=root.path("first");let second=root.path("second");let alias=root.path("alias");
    fs::create_dir(&first).unwrap();fs::create_dir(&second).unwrap();symlink(&first,&alias).unwrap();
    let result=publish_with(&alias.join("copy"),b"copy", |_|{fs::remove_file(&alias)?;symlink(&second,&alias)});
    assert!(result.is_err());assert_eq!(fs::read_dir(&first).unwrap().count(),0);
    assert_eq!(fs::read_dir(&second).unwrap().count(),0);
}
#[test]
fn replaced_staging_is_refused_without_removing_foreign_alias() {
    let root=Fixture::new();let original=root.path("original");let target=root.path("copy");
    fs::write(&original,b"original").unwrap();let mut foreign=None;
    let result=publish_with(&target,b"copy",|stage|{fs::remove_file(stage)?;fs::hard_link(&original,stage)?;
            foreign=Some(stage.file_name().unwrap().to_owned());Ok(())});
    assert!(result.is_err());assert!(!target.exists());assert_eq!(fs::read(&original).unwrap(),b"original");
    assert_eq!(fs::read(root.0.join(foreign.unwrap())).unwrap(),b"original");
}
#[test]
fn publication_failure_cleans_owned_staging_and_preserves_existing_target() {
    let root=Fixture::new();let target=root.path("directory");fs::create_dir(&target).unwrap();
    assert!(publish(&target,b"copy").is_err());assert!(target.is_dir());
    assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
}
#[test]
fn replacement_preserves_existing_file_permissions() {
    let root=Fixture::new();let target=root.path("copy");fs::write(&target,b"old").unwrap();
    fs::set_permissions(&target,fs::Permissions::from_mode(0o640)).unwrap();
    super::super::write(&target,b"new").unwrap();assert_eq!(fs::read(&target).unwrap(),b"new");
    assert_eq!(fs::metadata(target).unwrap().permissions().mode() & 0o777,0o640);
}
#[test]
fn confirmed_parent_retarget_refuses_without_creating_staging() {
    let root=Fixture::new();let first=root.path("first");let second=root.path("second");let alias=root.path("alias");
    fs::create_dir(&first).unwrap();fs::create_dir(&second).unwrap();symlink(&first,&alias).unwrap();
    let path=alias.join("copy");let captured=super::super::capture_output(&path).unwrap();
    fs::remove_file(&alias).unwrap();symlink(&second,&alias).unwrap();
    assert!(super::super::write_captured(&captured,b"copy").is_err());
    assert_eq!(fs::read_dir(first).unwrap().count(),0);assert_eq!(fs::read_dir(second).unwrap().count(),0);
}
#[test]
fn confirmed_replacement_and_in_place_edit_are_not_overwritten() {
    let root=Fixture::new();let path=root.path("copy");
    for replace in [false,true] {
        fs::write(&path,b"old").unwrap();let captured=super::super::capture_output(&path).unwrap();
        if replace { fs::remove_file(&path).unwrap(); }
        fs::write(&path,b"Newer destination contents").unwrap();
        let facts=EntryFacts::from(&fs::symlink_metadata(&path).unwrap());
        assert!(super::super::write_captured(&captured,b"copy").is_err());
        assert_eq!(fs::read(&path).unwrap(),b"Newer destination contents");
        assert!(EntryFacts::from(&fs::symlink_metadata(&path).unwrap())==facts);
        assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
    }
}
#[test]
fn confirmed_absent_entry_becoming_present_is_preserved() {
    let root=Fixture::new();let path=root.path("copy");let captured=super::super::capture_output(&path).unwrap();
    fs::write(&path,b"Another producer").unwrap();let facts=EntryFacts::from(&fs::symlink_metadata(&path).unwrap());
    assert!(super::super::write_captured(&captured,b"copy").is_err());
    assert_eq!(fs::read(&path).unwrap(),b"Another producer");
    assert!(EntryFacts::from(&fs::symlink_metadata(&path).unwrap())==facts);
    assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
}
#[test]
fn confirmed_change_during_staging_cleans_only_owned_output() {
    let root=Fixture::new();let path=root.path("copy");fs::write(&path,b"old").unwrap();
    let captured=capture(&path).unwrap();
    assert!(publish_checked(&path,b"copy",Some(&captured),|_|fs::write(&path,b"Concurrent edit")).is_err());
    assert_eq!(fs::read(&path).unwrap(),b"Concurrent edit");assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
}
#[test]
fn confirmed_ordinary_publication_preserves_existing_permissions() {
    let root=Fixture::new();let path=root.path("copy");fs::write(&path,b"old").unwrap();
    fs::set_permissions(&path,fs::Permissions::from_mode(0o640)).unwrap();
    let captured=super::super::capture_output(&path).unwrap();assert_eq!(captured.path(),path);
    super::super::write_captured(&captured,b"copy").unwrap();assert_eq!(fs::read(&path).unwrap(),b"copy");
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode()&0o777,0o640);
    assert_eq!(fs::read_dir(&root.0).unwrap().count(),1);
}
