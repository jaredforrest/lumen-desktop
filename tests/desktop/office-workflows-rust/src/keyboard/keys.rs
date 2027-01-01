use crate::{Result, error as fail};
pub type Event = (&'static str, u32, u32);
pub(super) fn modifier(name: &str) -> Option<u32> {
    Some(match name {
        "shift" => 1,
        "ctrl" => 4,
        "alt" => 8,
        "logo" => 64,
        _ => return None,
    })
}
pub fn special(name: &str) -> Option<u32> {
    const NAVIGATION: &[(&str, u32)] = &[
        ("Left", 105),
        ("Right", 106),
        ("Up", 103),
        ("Down", 108),
        ("Home", 102),
        ("End", 107),
    ];
    const CONTROL: &[(&str, u32)] = &[
        ("Escape", 1),
        ("Return", 28),
        ("Tab", 15),
        ("BackSpace", 14),
        ("Delete", 111),
        ("F11", 87),
        ("F12", 88),
        ("space", 57),
        ("minus", 12),
    ];
    NAVIGATION
        .iter()
        .chain(CONTROL)
        .find_map(|(key, code)| (*key == name).then_some(*code))
}

pub(super) fn plain(character: char) -> Option<u32> {
    // Evdev positions along each US keyboard row.
    for (keys, start) in [
        ("1234567890-=", 2),
        ("qwertyuiop[]", 16),
        ("asdfghjkl;'", 30),
        ("`", 41),
        ("\\zxcvbnm,./", 43),
        (" ", 57),
    ] {
        if let Some(offset) = keys.find(character) {
            return Some(start + offset as u32);
        }
    }
    None
}
fn character_event(character: char) -> Result<(u32, u32)> {
    if let Some(code) = plain(character) {
        return Ok((code, 0));
    }
    let shifted = "!@#$%^&*()_+{}:\"~|<>?";
    let underlying = "1234567890-=[];'`\\,./";
    let key = shifted
        .chars()
        .zip(underlying.chars())
        .find_map(|(symbol, key)| (symbol == character).then_some(key));
    if let Some(key) = key {
        return Ok((plain(key).ok_or("shift code")?, 1));
    }
    if character.is_ascii_uppercase() {
        let letter = character.to_ascii_lowercase();
        return Ok((plain(letter).ok_or("letter code")?, 1));
    }
    Err(fail(
        "Use the private clipboard for non-US text; no layout guessing",
    ))
}
pub fn text_events(value: &str) -> Result<Vec<Event>> {
    let mut events = Vec::new();
    for character in value.chars() {
        let (code, mods) = character_event(character)?;
        events.extend([("m", mods, 0), ("k", code, 1), ("k", code, 0)]);
    }
    events.push(("m", 0, 0));
    Ok(events)
}
