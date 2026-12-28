use super::*;
#[test]
fn endpoint_tree_and_symlink_undo_preserve_originals() {
    let s = Service::new();
    let tree = s.root.join("source/tree");
    fs::create_dir_all(tree.join("nested")).unwrap();
    fs::write(tree.join("nested/file"), b"retained tree").unwrap();
    std::os::unix::fs::symlink("nested/file", tree.join("link")).unwrap();
    assert_eq!(s.run("copy", &[tree.clone()], "skip")["state"], "complete");
    let undo = s.run("undo", &[], "skip");
    assert_eq!(undo["state"], "complete", "{undo}");
    let recovered = PathBuf::from(undo["recoveryPath"].as_str().unwrap());
    assert_eq!(
        fs::read(recovered.join("nested/file")).unwrap(),
        b"retained tree"
    );
    assert_eq!(
        fs::read_link(recovered.join("link")).unwrap(),
        Path::new("nested/file")
    );
    assert!(tree.join("nested/file").exists());
    assert_eq!(s.run("restore", &[recovered], "skip")["state"], "complete");
    let link = s.root.join("source/top-link");
    std::os::unix::fs::symlink("tree/nested/file", &link).unwrap();
    assert_eq!(s.run("copy", &[link.clone()], "skip")["state"], "complete");
    let undo = s.run("undo", &[], "skip");
    assert_eq!(undo["state"], "complete", "{undo}");
    assert_eq!(
        fs::read_link(Path::new(undo["recoveryPath"].as_str().unwrap())).unwrap(),
        Path::new("tree/nested/file")
    );
    assert!(link.is_symlink());
    assert_eq!(
        fs::read(tree.join("nested/file")).unwrap(),
        b"retained tree"
    );
}
#[test]
fn endpoint_changed_replaced_new_child_and_parent_refuse() {
    for kind in ["changed", "replaced", "new-child", "parent"] {
        let s = Service::new();
        let source = s.root.join("source/item");
        if kind == "new-child" {
            fs::create_dir(&source).unwrap();
            fs::write(source.join("a"), b"source").unwrap();
        } else {
            fs::write(&source, b"source").unwrap();
        }
        assert_eq!(
            s.run("copy", &[source.clone()], "skip")["state"],
            "complete"
        );
        let target = s.root.join("target/item");
        match kind {
            "changed" => {
                edit_preserving_mtime(&target);
            }
            "replaced" => {
                fs::remove_file(&target).unwrap();
                fs::write(&target, b"replacement").unwrap();
            }
            "new-child" => fs::write(target.join("new"), b"new work").unwrap(),
            "parent" => {
                fs::rename(s.root.join("target"), s.root.join("old-target")).unwrap();
                fs::create_dir(s.root.join("target")).unwrap();
                fs::write(&target, b"foreign").unwrap();
            }
            _ => unreachable!(),
        }
        assert_eq!(s.run("undo", &[], "skip")["state"], "failed", "{kind}");
        assert!(target.exists(), "{kind}");
        assert!(source.exists());
        if kind == "new-child" {
            assert_eq!(fs::read(target.join("new")).unwrap(), b"new work");
        }
    }
}
fn edit_preserving_mtime(target: &std::path::Path) {
    let meta = fs::metadata(&target).unwrap();
    fs::write(&target, b"edited").unwrap();
    use std::os::unix::fs::MetadataExt;
    let name = std::ffi::CString::new(target.as_os_str().as_encoded_bytes()).unwrap();
    let times = [
        libc::timespec {
            tv_sec: 0,
            tv_nsec: libc::UTIME_OMIT,
        },
        libc::timespec {
            tv_sec: meta.mtime(),
            tv_nsec: meta.mtime_nsec(),
        },
    ];
    assert_eq!(
        unsafe {
            libc::utimensat(
                libc::AT_FDCWD,
                name.as_ptr(),
                times.as_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        },
        0
    );
}
