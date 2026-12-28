use super::*;
fn event(corner: &str) -> Value {
    json!({"version":1,"kind":"lumen-corner","corner":corner,
    "output":"A","modifiers":[],"locked":false,"fullscreen":false,"adjacent":false})
}
#[test]
fn safeguards_and_reentry() {
    let mut policy = CornerPolicy::new(json!({"top-left":{"action":"overview"}})).unwrap();
    assert_eq!(
        policy.transition(&event("top-left")).unwrap().as_deref(),
        Some("overview")
    );
    assert_eq!(policy.transition(&event("top-left")).unwrap(), None);
    policy
        .transition(&json!({"version":1,"kind":"lumen-corner","corner":null}))
        .unwrap();
    let mut locked = event("top-left");
    locked["locked"] = json!(true);
    assert_eq!(policy.transition(&locked).unwrap(), None);
    assert_eq!(policy.transition(&event("top-left")).unwrap(), None);
}
#[test]
fn invalid_config_is_rejected() {
    for value in [
        json!({"bad":{}}),
        json!({"top-left":{"action":"exec rm"}}),
        json!({"top-left":{"modifiers":["super","super"]}}),
        json!({"top-left":{"allowFullscreen":1}}),
    ] {
        assert!(validate(&value).is_err());
    }
}
