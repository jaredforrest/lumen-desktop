use super::*;

use super::desktop::placement_commands;
use super::palette::contrast;
use super::validation::valid;
#[test]
fn toronto_and_polar_appearance() {
    let zone = chrono_tz::America::Toronto;
    let day = parsed_time(Some("2026-11-14T12:00:00-05:00"), zone).unwrap();
    let night = parsed_time(Some("2026-11-14T20:00:00-05:00"), zone).unwrap();
    assert_eq!(solar(day, 43.7, -79.4).0, "light");
    assert_eq!(solar(night, 43.7, -79.4).0, "dark");
    assert!(solar(day, 43.7, -79.4).2.ends_with("-05:00"));
    let summer = parsed_time(Some("2026-06-21T12:00:00Z"), chrono_tz::UTC).unwrap();
    let winter = parsed_time(Some("2026-12-21T12:00:00Z"), chrono_tz::UTC).unwrap();
    assert_eq!(solar(summer, 80.0, 0.0).0, "light");
    assert_eq!(solar(winter, 80.0, 0.0).0, "dark");
}
#[test]
fn london_solar_day_and_night() {
    let noon = parsed_time(Some("2026-06-21T12:00:00+01:00"), London).unwrap();
    let midnight = parsed_time(Some("2026-06-21T00:00:00+01:00"), London).unwrap();
    assert_eq!(solar(noon, 51.5074, -0.1278).0, "light");
    assert_eq!(solar(midnight, 51.5074, -0.1278).0, "dark");
    assert!(solar(noon, 51.5074, -0.1278).1.contains("+01:00"));
    // Astral's London 2026 solstice times are 04:43:27 and 21:21:12.
    let rise = DateTime::parse_from_rfc3339(&solar(noon, 51.5074, -0.1278).1).unwrap();
    let set = DateTime::parse_from_rfc3339(&solar(noon, 51.5074, -0.1278).2).unwrap();
    assert!((rise.timestamp() - 1_782_013_407).abs() < 90);
    assert!((set.timestamp() - 1_782_073_272).abs() < 90);
}
#[test]
fn rejects_invalid_preferences() {
    assert!(!valid("mode", &json!("invalid")));
    assert!(!valid("dockMagnification", &json!(1)));
    assert!(valid("accent", &json!("graphite")));
}
#[test]
fn validates_extended_preferences_and_layouts() {
    for value in [json!(1), json!(1.15), json!(1.3), json!(1.5)] {
        assert!(valid("textScale", &value));
    }
    for value in [json!(true), json!(2), json!(1.25), json!("1.5")] {
        assert!(!valid("textScale", &value));
    }
    assert!(valid(
        "dockPins",
        &json!(["brave-browser", "org.gnome.Evince.desktop"])
    ));
    assert!(!valid("dockPins", &json!(["same", "same"])));
    assert!(valid("dockFiles", &json!(["/fixture/report.pdf"])));
    assert!(!valid("dockFiles", &json!(["/bad\tpath"])));
    assert!(valid(
        "dockFolders",
        &json!([{"path":"/folder","sort":"name","descending":false,"presentation":"grid"}])
    ));
    assert!(!valid("dockFolders", &json!([{"path":"relative"}])));
    assert!(valid_option("windows", "tileGap", &json!(32)));
    assert!(!valid_option("windows", "tileGap", &json!(33)));
    assert!(valid_option("menuBar", "visibility", &json!("desktop")));
    assert!(!valid_option("menuBar", "visibility", &json!("automatic")));
    assert!(valid_option(
        "search",
        "disabledProviders",
        &json!(["files", "clipboard"])
    ));
    assert!(!valid_option(
        "search",
        "disabledProviders",
        &json!(["files", "files"])
    ));
    assert_eq!(
        placement_commands(
            &json!({"tileMargins":true,"titlebarDoubleClick":"zoom"}),
            false
        ),
        ["lumen_window margins enable"]
    );
    assert_eq!(
        placement_commands(
            &json!({"tileMargins":true,"titlebarDoubleClick":"zoom"}),
            true
        )
        .len(),
        2
    );
}
#[test]
fn semantic_palette_keeps_text_readable() {
    let palettes: Value = serde_json::from_str(PALETTE).unwrap();
    for mode in ["light", "dark", "black"] {
        for (accent, _, _) in ACCENTS {
            for increased in [false, true] {
                check_accent(&palettes, mode, accent, increased);
            }
        }
    }
    let mut altered = palettes.clone();
    altered["light"]["selectedText"] = json!("#ffffff");
    assert_eq!(
        resolve_palette(&altered, "light", &json!({"accent":"red"})).unwrap()["selectedText"],
        "#ffffff"
    );
    assert_eq!(
        resolve_palette(&altered, "light", &json!({"accent":"blue"})).unwrap()["selectedText"],
        "#ffffff"
    );
}

fn check_contrast(colors: &Value, mode: &str, accent: &str) {
    for foreground in ["text", "muted", "error", "success", "warning"] {
        for surface in ["background", "surface", "field", "hover"] {
            assert!(
                contrast(
                    colors[foreground].as_str().unwrap(),
                    colors[surface].as_str().unwrap()
                ) >= 4.5,
                "{mode}/{accent}/{foreground}/{surface}"
            );
        }
    }
}
fn check_accent(palettes: &Value, mode: &str, accent: &str, increased: bool) {
    let colors = resolve_palette(
        palettes,
        mode,
        &json!({"accent":accent,"increaseContrast":increased}),
    )
    .unwrap();
    check_contrast(&colors, mode, accent);
    assert!(
        contrast(
            colors["selectedText"].as_str().unwrap(),
            colors["accent"].as_str().unwrap()
        ) >= 4.5
    );
    assert!(
        contrast(
            colors["destructiveText"].as_str().unwrap(),
            colors["destructiveFill"].as_str().unwrap()
        ) >= 4.5
    );
    if increased {
        for surface in ["background", "surface", "field"] {
            assert!(
                contrast(
                    colors["border"].as_str().unwrap(),
                    colors[surface].as_str().unwrap()
                ) >= 3.0
            );
        }
    }
}
