use super::*;
use zbus::zvariant::Value;
fn properties(status: &str) -> HashMap<String, OwnedValue> {
    HashMap::from([
        ("CanControl".into(), OwnedValue::from(true)),
        ("CanPause".into(), OwnedValue::from(true)),
        ("CanPlay".into(), OwnedValue::from(true)),
        ("CanGoNext".into(), OwnedValue::from(true)),
        ("CanGoPrevious".into(), OwnedValue::from(true)),
        (
            "PlaybackStatus".into(),
            OwnedValue::try_from(Value::from(status)).unwrap(),
        ),
    ])
}
#[test]
fn capabilities_gate_each_action() {
    let mut player = properties("Playing");
    assert!(capable(&player, "play-pause") && capable(&player, "next"));
    player.insert("CanPause".into(), OwnedValue::from(false));
    assert!(!capable(&player, "play-pause"));
    player.insert("CanGoPrevious".into(), OwnedValue::from(false));
    assert!(!capable(&player, "previous"));
    player.insert("CanControl".into(), OwnedValue::from(false));
    assert!(!capable(&player, "next"));
    assert!(!capable(&player, "delete"));
}
#[test]
fn playing_has_priority() {
    assert!(playing(&properties("Playing")));
    assert!(!playing(&properties("Paused")));
}
#[test]
fn relay_player_is_excluded() {
    assert!(eligible_name("org.mpris.MediaPlayer2.real"));
    assert!(!eligible_name("org.mpris.MediaPlayer2.playerctld"));
    assert!(!eligible_name("unrelated"));
}
