use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn rows() -> BTreeMap<u32, Vec<String>> {
    let source = include_str!("../../../fixtures/x11-us.xkb");
    let mut declared = BTreeSet::new();
    let mut rows = BTreeMap::new();
    for line in source.lines() {
        let line = line.trim();
        if let Some((name, code)) = line
            .strip_prefix("<K")
            .and_then(|value| value.split_once(">="))
        {
            let name: u32 = name.parse().unwrap();
            let code: u32 = code.trim_end_matches(';').parse().unwrap();
            assert_eq!(name, code);
            assert!((8..=255).contains(&code));
            assert!(declared.insert(code), "duplicate X11 keycode {code}");
        }
        if let Some((name, values)) = line
            .strip_prefix("key <K")
            .and_then(|value| value.split_once("> { ["))
        {
            let code: u32 = name.parse().unwrap();
            let values = values
                .split(']')
                .next()
                .unwrap()
                .split(',')
                .map(|value| value.trim().to_owned())
                .collect();
            assert!(
                rows.insert(code - 8, values).is_none(),
                "duplicate evdev mapping"
            );
        }
    }
    assert!(rows.keys().all(|code| declared.contains(&(code + 8))));
    for code in [1, 15, 28, 57, 102, 103, 105, 106, 107, 108, 111] {
        assert!(rows.contains_key(&code), "missing supported key {code}");
    }
    rows
}

#[test]
fn physical_us_fixture_covers_plain_shifted_and_navigation() {
    let rows = rows();
    for (unshifted, shifted) in [
        ('1', "exclam"),
        ('2', "at"),
        ('3', "numbersign"),
        ('4', "dollar"),
        ('5', "percent"),
        ('6', "asciicircum"),
        ('7', "ampersand"),
        ('8', "asterisk"),
        ('9', "parenleft"),
        ('0', "parenright"),
        ('-', "underscore"),
        ('=', "plus"),
        ('[', "braceleft"),
        (']', "braceright"),
        (';', "colon"),
        ('\'', "quotedbl"),
        ('`', "asciitilde"),
        ('\\', "bar"),
        (',', "less"),
        ('.', "greater"),
        ('/', "question"),
    ] {
        let code = plain(unshifted).unwrap();
        assert_eq!(rows[&code][1], shifted, "shifted {unshifted}");
    }
    for letter in "abcdefghijklmnopqrstuvwxyz".chars() {
        let code = plain(letter).unwrap();
        assert_eq!(
            rows[&code],
            [letter.to_string(), letter.to_ascii_uppercase().to_string()]
        );
    }
    for (name, code) in [
        ("Left", 105),
        ("Right", 106),
        ("Up", 103),
        ("Down", 108),
        ("Home", 102),
        ("End", 107),
        ("Return", 28),
        ("Escape", 1),
        ("Tab", 15),
    ] {
        assert_eq!(rows[&code], [name.to_owned()]);
    }
}

#[test]
fn fixture_declares_modifier_maps() {
    let source = include_str!("../../../fixtures/x11-us.xkb");
    for modifier in [
        "Shift {<K050>,<K062>}",
        "Control {<K037>,<K105>}",
        "Mod1 {<K064>,<K108>}",
        "Mod4 {<K133>,<K134>}",
    ] {
        assert!(
            source.contains(&format!("modifier_map {modifier};")),
            "missing {modifier}"
        );
    }
}
