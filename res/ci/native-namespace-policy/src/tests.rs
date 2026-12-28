use super::runner::for_each_profile;
use super::*;
mod receipts;

fn fixture() -> PathBuf {
    let path = env::temp_dir().join(format!(
        "lumen-policy-{}",
        fs::read_to_string("/proc/sys/kernel/random/uuid")
            .unwrap()
            .trim()
    ));
    fs::create_dir(&path).unwrap();
    path
}
#[test]
fn only_hosted_ubuntu_is_allowed() {
    let environment = BTreeMap::from([
        ("GITHUB_ACTIONS".into(), "true".into()),
        ("RUNNER_ENVIRONMENT".into(), "github-hosted".into()),
        ("RUNNER_OS".into(), "Linux".into()),
    ]);
    let release = BTreeMap::from([
        ("ID".into(), "ubuntu".into()),
        ("VERSION_ID".into(), "24.04".into()),
    ]);
    assert!(hosted(&environment, &release).is_ok());
    for (key, value) in [
        ("RUNNER_ENVIRONMENT", "self-hosted"),
        ("RUNNER_OS", "Windows"),
    ] {
        let mut wrong = environment.clone();
        wrong.insert(key.into(), value.into());
        assert!(hosted(&wrong, &release).is_err());
    }
    let mut wrong = release.clone();
    wrong.insert("ID".into(), "nixos".into());
    assert!(hosted(&environment, &wrong).is_err());
    assert!(hosted(&BTreeMap::new(), &release).is_err());
}
#[test]
fn profile_attaches_only_the_exact_immutable_executable() {
    let path = format!(
        "/nix/store/{}-util-linux-2.42.3-bin/bin/unshare",
        "a".repeat(32)
    );
    let (name, text) = profile_for(&path).unwrap();
    assert!(
        text.contains(&format!("\"{path}\"")) && text.contains("userns,") && !text.contains('*')
    );
    assert_eq!(profile_for(&path).unwrap(), (name, text));
    for wrong in [
        "/usr/bin/unshare".to_owned(),
        format!("{path}\"\n}}"),
        path.replace("/bin/unshare", "/bin/bash"),
    ] {
        assert!(profile_for(&wrong).is_err());
    }
}
#[test]
fn bubblewrap_profile_is_exact_and_does_not_match_other_tools() {
    let path = format!("/nix/store/{}-bubblewrap-0.11.0/bin/bwrap", "b".repeat(32));
    let (_, text) = profile_for(&path).unwrap();
    assert!(text.contains(&format!("\"{path}\"")) && !text.contains('*'));
    for wrong in [
        path.replace("/bin/bwrap", "/bin/unshare"),
        path.replace("-bubblewrap-", "-other-"),
        format!("{path}/../bwrap"),
        "/usr/bin/bwrap".into(),
    ] {
        assert!(profile_for(&wrong).is_err());
    }
}
#[test]
fn both_exact_profiles_are_attempted_when_first_action_fails() {
    let mut attempts = Vec::new();
    let error = for_each_profile(|name, executable| {
        attempts.push(name.to_owned());
        assert!(profile_for(executable).is_ok());
        if name == "bwrap" {
            Err("retained failure".into())
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(attempts, ["bwrap", "unshare"]);
    assert!(error.contains("bwrap: retained failure"));
}
