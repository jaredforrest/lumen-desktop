use super::*;

// ControlCentre binds the subtitle immediately following Theme to Theme.dark.
// Keep the original rectangle and all other labels fixed during the transition.
pub(super) fn expected_geometry(
    family: &str,
    initial: &Value,
    mode: &str,
    geometry: &[(Value, Value)],
) -> Result<Vec<(Value, Value)>> {
    let mut expected = geometry.to_vec();
    if family == "controls" {
        let index = geometry
            .iter()
            .position(|(text, _)| text == "Theme")
            .ok_or("Missing Theme control")?;
        let subtitle = expected
            .get_mut(index + 1)
            .ok_or("Missing Theme subtitle")?;
        let old = if initial["dark"] == true {
            "Dark"
        } else {
            "Light"
        };
        need(subtitle.0 == old, "Wrong initial Theme subtitle")?;
        subtitle.0 = json!(if mode == "dark" { "Dark" } else { "Light" });
    }
    Ok(expected)
}

#[test]
fn only_theme_subtitle_changes() {
    let labels = vec![
        (json!("Theme"), json!(1)),
        (json!("Light"), json!(2)),
        (json!("Light"), json!(3)),
    ];
    let initial = json!({"dark":false});
    let dark = expected_geometry("controls", &initial, "dark", &labels).unwrap();
    assert_eq!(
        dark,
        vec![
            labels[0].clone(),
            (json!("Dark"), json!(2)),
            labels[2].clone()
        ]
    );
    assert_eq!(
        expected_geometry("launcher", &initial, "dark", &labels).unwrap(),
        labels
    );
    assert!(expected_geometry("controls", &initial, "light", &dark).is_err());
}
