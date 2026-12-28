
use super::*;
#[test]
fn ssh_fixture_is_explicit_and_requires_private_pty() {
    let args = [
        "--source",
        "/source",
        "--output",
        "/output",
        "--ssh-fixture",
        "--",
        "/command",
    ];
    assert!(arguments(args.into_iter().map(OsString::from)).is_err());
    let ordinary = tempfile::tempdir().unwrap();
    write_etc(ordinary.path(), false).unwrap();
    let plain = fs::read_to_string(ordinary.path().join("passwd")).unwrap();
    assert_eq!(plain.lines().count(), 1);
    assert!(!ordinary.path().join("shadow").exists());
    let ssh = tempfile::tempdir().unwrap();
    write_etc(ssh.path(), true).unwrap();
    let accounts = fs::read_to_string(ssh.path().join("passwd")).unwrap();
    let uid = unsafe { libc::getuid() };
    assert_eq!(accounts.lines().count(), 2);
    assert!(
        accounts
            .lines()
            .all(|line| line.split(':').nth(2) == Some(uid.to_string().as_str()))
    );
    assert!(
        accounts
            .lines()
            .all(|line| line.ends_with(env!("LUMEN_PRIVATE_SSH_SHELL")))
    );
    assert_eq!(
        fs::read_to_string(ssh.path().join("shadow")).unwrap(),
        "fixture:*:20000:0:99999:7:::\n"
    );
}
#[test]
fn output_must_be_empty_and_private() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let output = root.path().join("output");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&output).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(validate(&source, &output).is_ok());
    fs::write(output.join("sentinel"), "unchanged").unwrap();
    assert!(validate(&source, &output).is_err());
    fs::remove_file(output.join("sentinel")).unwrap();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o777)).unwrap();
    assert!(validate(&source, &output).is_err());
}
#[test]
fn forwarded_environment_excludes_secrets_and_host_paths() {
    let values = runtime_environment([("FIXTURE_SECRET".into(), "not forwarded".into())]);
    assert!(!values.contains_key(OsStr::new("FIXTURE_SECRET")));
    assert_eq!(
        values.get(OsStr::new("DBUS_SYSTEM_BUS_ADDRESS")).unwrap(),
        "unix:path=/run/fixture/inert-system"
    );
}
#[test]
fn software_allocator_requires_character_identity_and_sysfs_name() {
    let expected = DeviceIdentity {
        dev: 7,
        ino: 5,
        rdev: 10,
    };
    assert!(device_identity_matches(true, expected, expected));
    assert!(!device_identity_matches(false, expected, expected));
    assert!(!device_identity_matches(
        true,
        DeviceIdentity { ino: 6, ..expected },
        expected
    ));
    assert!(!device_identity_matches(
        true,
        DeviceIdentity {
            rdev: 11,
            ..expected
        },
        expected
    ));
    assert!(sysfs_device_matches(
        "10:267",
        "10:267\n",
        "MAJOR=10\nMINOR=267\nDEVNAME=udmabuf\n"
    ));
    assert!(!sysfs_device_matches(
        "10:267",
        "10:268\n",
        "DEVNAME=udmabuf\n"
    ));
    assert!(!sysfs_device_matches(
        "10:267",
        "10:267\n",
        "DEVNAME=other\n"
    ));
}
