use super::{Args, Result, owned_geometry};
type Options = std::collections::HashMap<String, String>;
#[derive(Default)]
struct Flags {
    watch: bool,
    restore_owned: bool,
}
fn options() -> Result<(Options, Flags)> {
    let mut values = std::collections::HashMap::new();
    let mut flags = Flags::default();
    let mut input = std::env::args().skip(1);
    while let Some(key) = input.next() {
        if key == "--watch" {
            flags.watch = true;
            continue;
        }
        if key == "--restore-owned" {
            flags.restore_owned = true;
            continue;
        }
        if !key.starts_with("--") {
            return Err("Invalid geometry argument".into());
        }
        values.insert(key, input.next().ok_or("Missing geometry value")?);
    }
    Ok((values, flags))
}
fn number(values: &Options, key: &str, default: i64) -> Result<i64> {
    values
        .get(key)
        .map(|value| value.parse::<i64>().map_err(|_| format!("Invalid {key}")))
        .unwrap_or(Ok(default))
}
fn validate(values: &Options, flags: &Flags) -> Result<(u64, Option<String>, i64)> {
    let number = |key, default| number(values, key, default);
    let margin_width = values.get("--margin-width");
    let margin_height = values.get("--margin-height");
    if margin_width.is_some() != margin_height.is_some() {
        return Err("Both native workspace margins are required".into());
    }
    let preferred_width = values.get("--preferred-width");
    let preferred_height = values.get("--preferred-height");
    if preferred_width.is_some() != preferred_height.is_some() {
        return Err("Both preferred dimensions are required".into());
    }
    let container = number("--container", 0)?;
    if container < 0 {
        return Err("Invalid captured container".into());
    }
    let owner_key = values.get("--owner-key").cloned();
    if let Some(key) = &owner_key {
        owned_geometry::owner_key(key)?;
        if !flags.watch {
            return Err("Owned registration requires the geometry observer".into());
        }
    }
    if flags.restore_owned && owner_key.is_none() {
        return Err("Owned restoration requires an explicit registered owner".into());
    }
    let observer_token = number("--observer-token", 0)?;
    if owner_key.is_some() && observer_token < 1 {
        return Err("Invalid observer token".into());
    }
    Ok((container as u64, owner_key, observer_token))
}
pub(super) fn arguments() -> Result<Args> {
    let (values, flags) = options()?;
    let (container, owner_key, observer_token) = validate(&values, &flags)?;
    let Flags {
        watch,
        restore_owned,
    } = flags;
    let number = |key, default| number(&values, key, default);
    let text = |key: &str| {
        values
            .get(key)
            .cloned()
            .ok_or_else(|| format!("Missing {key}"))
    };
    Ok(Args {
        app: text("--app")?,
        title: text("--title")?,
        container,
        watch,
        outer_width: number("--outer-width", 1)?,
        outer_height: number("--outer-height", 1)?,
        min_width: number("--minimum-width", 1)?,
        min_height: number("--minimum-height", 1)?,
        margins: if values.contains_key("--margin-width") {
            Some((number("--margin-width", 0)?, number("--margin-height", 0)?))
        } else {
            None
        },
        preferred: if values.contains_key("--preferred-width") {
            Some((
                number("--preferred-width", 0)?,
                number("--preferred-height", 0)?,
            ))
        } else {
            None
        },
        owner_key,
        restore_owned,
        observer_token,
    })
}
