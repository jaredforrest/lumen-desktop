//! Verify Quickshell's typed JSON adapter through an offscreen file round trip.
mod private_qml_root;
use std::fs;
mod offscreen_shell;
use std::process::Command;
#[test]
fn typed_json_adapter() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        let data = root.join("data.json");
        fs::write(
            &data,
            concat!(
                r#"{"numbers":[1,2,3],"words":["one","two"],"#,
                r#""details":{"label":"loaded"},"inlineJson":{"deep":{"ok":true}}}"#,
            ),
        )?;
        fs::write(
            root.join("shell.qml"),
            include_str!("quickshell_json_adapter_fixture.qml")
                .replace("FIXTURE_DATA_PATH", data.to_str().unwrap()),
        )?;
        let output =
            offscreen_shell::run(Command::new("quickshell").arg("-p").arg(&root), &root, 1000)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}\n{stderr}");
        assert!(
            output.status.success()
                && combined.contains("PASS typed JSON sequences serialized")
                && !combined.contains("FAIL "),
            "quickshell status: {}\n{combined}",
            output.status
        );
        let saved = fs::read_to_string(&data)?;
        let compact = compact_json(&saved);
        for field in [
            r#""numbers":[8,5]"#,
            r#""words":["literal # ü","second"]"#,
            r#""details":{"label":"saved"}"#,
            r#""inlineJson":{"deep":{"ok":false}}"#,
        ] {
            assert!(
                compact.contains(field),
                "Missing saved field {field}: {saved}"
            );
        }
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
fn compact_json(saved: &str) -> String {
    let mut compact = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for character in saved.chars() {
        if quoted {
            compact.push(character);
            match (escaped, character) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
        } else if character == '"' {
            quoted = true;
            compact.push(character);
        } else if !character.is_whitespace() {
            compact.push(character);
        }
    }
    compact
}
