use super::{HashSet, Physical};
fn words(source: &str) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut active = false;
    let mut quote = None;
    let mut chars = source.chars();
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some('\'') => current.push(ch),
            Some('"') if ch == '\\' => {
                current.push(chars.next().ok_or("Chord quoting is invalid")?)
            }
            Some('"') => current.push(ch),
            None if matches!(ch, '\'' | '"') => {
                quote = Some(ch);
                active = true;
            }
            None if ch == '\\' => {
                current.push(chars.next().ok_or("Chord quoting is invalid")?);
                active = true;
            }
            None if ch.is_whitespace() => {
                if active {
                    result.push(std::mem::take(&mut current));
                    active = false;
                }
            }
            None => {
                current.push(ch);
                active = true;
            }
            Some(_) => unreachable!("only single and double quotes are accepted"),
        }
    }
    if quote.is_some() {
        return Err("Chord quoting is invalid".into());
    }
    if active {
        result.push(current);
    }
    Ok(result)
}

fn parse_options(value: &str) -> Result<(String, HashSet<String>, String), String> {
    let mut tokens = words(value)?.into_iter();
    let mut flags = HashSet::new();
    let mut device = String::from("*");
    let mut key_token = None;
    while let Some(token) = tokens.next() {
        if key_token.is_none() && token.starts_with("--") {
            if let Some(value) = token.strip_prefix("--input-device=") {
                if value.is_empty() {
                    return Err("Input device must be explicit".into());
                }
                device = value.into();
            } else if [
                "--release",
                "--locked",
                "--inhibited",
                "--no-repeat",
                "--whole-window",
                "--border",
                "--exclude-titlebar",
            ]
            .contains(&token.as_str())
            {
                flags.insert(token);
            } else {
                return Err(format!("Unsupported binding option: {token}"));
            }
        } else if key_token.replace(token).is_some() || tokens.next().is_some() {
            return Err("A chord requires exactly one final key".into());
        }
    }
    let token = key_token.ok_or("A chord requires exactly one final key")?;
    Ok((token, flags, device))
}
fn parse_modifiers(parts: Vec<&str>) -> Result<Vec<&'static str>, String> {
    let mut modifiers = Vec::new();
    for part in parts {
        let modifier = match part.to_ascii_lowercase().as_str() {
            "shift" => "Shift",
            "lock" | "capslock" => "Lock",
            "control" | "ctrl" => "Control",
            "alt" | "mod1" => "Mod1",
            "mod2" => "Mod2",
            "mod3" => "Mod3",
            "mod4" | "super" => "Mod4",
            "mod5" => "Mod5",
            _ => return Err(format!("Unknown physical modifier: {part}")),
        };
        if modifiers.contains(&modifier) {
            return Err("A modifier occurs more than once".into());
        }
        modifiers.push(modifier);
    }
    let order = [
        "Shift", "Lock", "Control", "Mod1", "Mod2", "Mod3", "Mod4", "Mod5",
    ];
    modifiers.sort_by_key(|m| order.iter().position(|candidate| candidate == m).unwrap());
    Ok(modifiers)
}
pub(super) fn chord(value: &str) -> Result<Physical, String> {
    if value.is_empty() || value.chars().count() > 512 || value.chars().any(|c| (c as u32) < 32) {
        return Err("Chord must be a non-empty bounded string".into());
    }
    let (token, flags, device) = parse_options(value)?;
    let mut parts: Vec<_> = token.split('+').collect();
    let key = parts.pop().unwrap_or("");
    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.,/;[]\\`-=".contains(&b))
    {
        return Err("Use an explicit keysym name for the final key".into());
    }
    let modifiers = parse_modifiers(parts)?;
    let key = match key.to_ascii_lowercase().as_str() {
        "esc" => "escape".into(),
        "enter" => "return".into(),
        _ => key.to_ascii_lowercase(),
    };
    Ok(Physical {
        key,
        modifiers,
        trigger: if flags.contains("--release") {
            "release"
        } else {
            "press"
        }
        .into(),
        device,
        locked: flags.contains("--locked"),
        inhibited: flags.contains("--inhibited"),
    })
}
