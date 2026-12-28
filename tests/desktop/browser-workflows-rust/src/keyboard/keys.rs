use crate::{Result, fail};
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
    const KEYS: &[(&str, u32)] = &[
        ("Escape", 1),
        ("Return", 28),
        ("Tab", 15),
        ("BackSpace", 14),
        ("Delete", 111),
        ("Left", 105),
        ("Right", 106),
        ("Up", 103),
        ("Down", 108),
        ("Home", 102),
        ("End", 107),
        ("F10", 68),
        ("F11", 87),
        ("F12", 88),
        ("space", 57),
        ("minus", 12),
    ];
    KEYS.iter()
        .find(|(key, _)| *key == name)
        .map(|(_, code)| *code)
}

pub(super) fn plain(character: char) -> Option<u32> {
    let code = match character {
        '1'..='9' => (character as u32 - '1' as u32) + 2,
        '0' => 11,
        '-' => 12,
        '=' => 13,
        '[' => 26,
        ']' => 27,
        ';' => 39,
        '\'' => 40,
        '`' => 41,
        '\\' => 43,
        ',' => 51,
        '.' => 52,
        '/' => 53,
        ' ' => 57,
        _ => return letter(character),
    };
    Some(code)
}
fn character_event(character: char) -> Result<(u32, u32)> {
    if let Some(code) = plain(character) {
        return Ok((code, 0));
    }
    let shifted = "!@#$%^&*()_+{}:\"~|<>?";
    let underlying = "1234567890-=[];'`\\,./";
    if let Some(index) = shifted.find(character) {
        return Ok((
            plain(underlying.chars().nth(index).ok_or("shift map")?).ok_or("shift code")?,
            1,
        ));
    }
    if character.is_ascii_uppercase() {
        return Ok((
            plain(character.to_ascii_lowercase()).ok_or("letter code")?,
            1,
        ));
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

fn letter(character: char) -> Option<u32> {
    for (letters, start) in [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)] {
        if let Some(index) = letters.find(character) {
            return Some(start + index as u32);
        }
    }
    None
}
