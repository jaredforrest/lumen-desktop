use super::{Path, Value, fs, json};
pub(super) fn detect_devices(output: &str) -> Vec<Value> {
    output
        .split("Display ")
        .skip(1)
        .filter_map(|block| {
            let bus = block.lines().find_map(|line| {
                line.split_once("I2C bus:")
                    .and_then(|(_, tail)| tail.trim().strip_prefix("/dev/i2c-"))
                    .and_then(|number| number.split_whitespace().next())
                    .filter(|number| {
                        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
                    })
            })?;
            let name = block
                .lines()
                .find_map(|line| line.split_once("Monitor:").map(|(_, tail)| tail.trim()))
                .filter(|name| !name.is_empty())
                .unwrap_or("Display");
            Some(json!({"bus":bus,"name":name}))
        })
        .collect()
}
pub(super) fn vcp_level(output: &str) -> Option<(f64, u32)> {
    let marker = output.find("VCP 10 C ")?;
    let mut values = output[marker + 9..].split_whitespace();
    let current = values.next()?.parse::<u32>().ok()?;
    let maximum = values.next()?.parse::<u32>().ok()?;
    (maximum > 0).then_some((current as f64 / maximum as f64, maximum))
}
pub(super) fn backlight_name(bus: &str) -> Option<&str> {
    bus.strip_prefix("backlight:").filter(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}
pub(super) fn backlight_device(root: &Path, name: &str) -> Option<Value> {
    let directory = root.join(name);
    let maximum = fs::read_to_string(directory.join("max_brightness"))
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()?;
    if maximum == 0 {
        return None;
    }
    let current = fs::read_to_string(directory.join("brightness"))
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()?;
    Some(
        json!({"bus":format!("backlight:{name}"),"name":format!("Built-in display ({name})"),
                "level":current.min(maximum) as f64/maximum as f64,"maximum":maximum}),
    )
}
pub(super) fn backlight_displays() -> Vec<Value> {
    let root = Path::new("/sys/class/backlight");
    let mut names = fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect::<Vec<_>>();
    names.sort();
    names
        .iter()
        .filter_map(|name| backlight_device(root, name))
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_parser_handles_missing_and_valid_values() {
        assert_eq!(
            detect_devices("Display 1\n I2C bus: /dev/i2c-9\n Monitor: Test\n")[0]["bus"],
            "9"
        );
        assert_eq!(vcp_level("VCP 10 C 30 80"), Some((0.375, 80)));
        assert_eq!(vcp_level("VCP 10 ERR"), None);
    }
    #[test]
    fn internal_backlights_are_detected_and_names_are_restricted() {
        assert_eq!(
            backlight_name("backlight:intel_backlight"),
            Some("intel_backlight")
        );
        for invalid in [
            "backlight:",
            "backlight:../intel_backlight",
            "backlight:a/b",
            "9",
        ] {
            assert_eq!(backlight_name(invalid), None);
        }
        let root = std::env::temp_dir().join(format!("lumen-backlight-test-{}", std::process::id()));
        fs::create_dir_all(root.join("intel_backlight")).unwrap();
        fs::write(root.join("intel_backlight/max_brightness"), "7500\n").unwrap();
        fs::write(root.join("intel_backlight/brightness"), "3750\n").unwrap();
        let device = backlight_device(&root, "intel_backlight").unwrap();
        assert_eq!(device["level"], 0.5);
        assert_eq!(device["maximum"], 7500);
        fs::write(root.join("intel_backlight/max_brightness"), "0").unwrap();
        assert!(backlight_device(&root, "intel_backlight").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
