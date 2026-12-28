use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

#[test]
fn provider_startup_restores_client_policy() {
    let mut environment = BTreeMap::from([
        ("FONTCONFIG_FILE".into(), "client-font".into()),
        ("XDG_CURRENT_DESKTOP".into(), "sway".into()),
        ("GTK_USE_PORTAL".into(), "1".into()),
        ("DBUS_SESSION_BUS_ADDRESS".into(), "old-private-bus".into()),
    ]);
    let child = presentation::start_preserving_client(&mut environment, |env| {
        env.insert("FONTCONFIG_FILE".into(), "provider-font".into());
        env.insert("XDG_CURRENT_DESKTOP".into(), "GNOME".into());
        env.insert("GTK_USE_PORTAL".into(), "0".into());
        env.insert("DBUS_SESSION_BUS_ADDRESS".into(), "new-private-bus".into());
        Ok::<_, String>(
            ["FONTCONFIG_FILE", "XDG_CURRENT_DESKTOP", "GTK_USE_PORTAL"]
                .map(|key| env[key].clone()),
        )
    })
    .unwrap();
    assert_eq!(child, ["provider-font", "GNOME", "0"]);
    assert_eq!(environment["FONTCONFIG_FILE"], "client-font");
    assert_eq!(environment["XDG_CURRENT_DESKTOP"], "sway");
    assert_eq!(environment["GTK_USE_PORTAL"], "1");
    assert_eq!(environment["DBUS_SESSION_BUS_ADDRESS"], "new-private-bus");
}
#[test]
fn provider_failure_restores_absent_policy() {
    let mut environment = BTreeMap::new();
    let result: std::result::Result<(), &str> =
        presentation::start_preserving_client(&mut environment, |env| {
            for key in presentation::KEYS {
                env.insert(key.into(), "provider".into());
            }
            Err("Synthetic provider failure")
        });
    assert_eq!(result, Err("Synthetic provider failure"));
    assert!(environment.is_empty());
}
#[test]
fn internal_entry_rejects_ambient_execution_before_state() {
    let root = tempfile::tempdir().unwrap();
    let output = root.path().join("artifacts");
    let error = boundary::validate_inside(&output).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Private application boundary required")
    );
    assert!(fs::read_dir(root.path()).unwrap().next().is_none());
}
#[test]
fn invocation_rejects_host_profile_and_external_origin() {
    let tool = std::env::var("PATH").ok().and_then(|path| {
        path.split(':')
            .map(std::path::Path::new)
            .map(|dir| dir.join("lumen-browser-invocation"))
            .find(|path| path.is_file())
    });
    let Some(tool) = tool else { return };
    let invoke = |profile: &str, url: &str| {
        Command::new(&tool)
            .args([
                "/nix/store/fixture-browser/bin/brave",
                profile,
                url,
                "normal",
                "false",
            ])
            .output()
            .unwrap()
    };
    let actual = invoke(
        "/home/fixture/Literal # profile",
        "http://127.0.0.1:8080/page",
    );
    assert!(actual.status.success());
    let command = String::from_utf8(actual.stdout).unwrap();
    assert!(command.contains("--user-data-dir=/home/fixture/Literal # profile"));
    assert!(
        ![
            "--no-sandbox",
            "--disable-setuid-sandbox",
            "--disable-seccomp",
            "--use-fake-ui"
        ]
        .iter()
        .any(|flag| command.contains(flag))
    );
    for (profile, url) in [
        ("/home/other/profile", "http://127.0.0.1:8080/page"),
        ("/home/fixture/../other", "http://127.0.0.1:8080/page"),
        ("/home/fixture/profile", "https://example.invalid/"),
    ] {
        assert!(!invoke(profile, url).status.success());
    }
}
#[test]
fn stable_physical_map_covers_printable_us_input() {
    for character in (32_u8..127).map(char::from) {
        let events = keyboard::text_events(&character.to_string()).unwrap();
        assert_eq!(events.last(), Some(&("m", 0, 0)));
        assert_eq!(events[1].0, "k");
        assert_eq!(events[1].1, events[2].1);
        assert_eq!(events[1].2, 1);
        assert_eq!(events[2].2, 0);
    }
    assert_eq!(keyboard::special("Escape"), Some(1));
    assert!(keyboard::text_events("é").is_err());
}
#[test]
fn painted_readback_requires_ink_and_alignment() {
    use paint::{Image, match_paint};
    let mut reference = Image::solid(64, 32, [255; 3]);
    for y in 8..=20 {
        for x in 8..=30 {
            reference.set(x, y, [0x21, 0x38, 0x4a]);
        }
    }
    let mut screen = Image::solid(100, 80, [255; 3]);
    assert_eq!(
        match_paint(&reference, &screen, (10.0, 12.0))["painted"],
        false
    );
    assert_eq!(
        match_paint(&Image::solid(64, 32, [255; 3]), &screen, (10.0, 12.0))["painted"],
        false
    );
    for y in 0..32 {
        for x in 0..64 {
            screen.set(10 + x, 12 + y, reference.pixel(x, y));
        }
    }
    assert_eq!(
        match_paint(&reference, &screen, (10.0, 12.0))["painted"],
        true
    );
    for shift in [1, 2] {
        let mut screen = Image::solid(100, 80, [255; 3]);
        for y in 0..32 {
            for x in 0..64 {
                screen.set(10 + x + shift, 12 + y, reference.pixel(x, y));
            }
        }
        assert_eq!(
            match_paint(&reference, &screen, (10.0, 12.0))["painted"],
            shift == 1
        );
    }
}
