//! Dispatch media keys to one capable, non-relay session player.
use std::{collections::HashMap, env, time::Duration};
use zbus::zvariant::OwnedValue;

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
type Result<T> = std::result::Result<T, String>;

fn field<T: TryFrom<OwnedValue>>(values: &HashMap<String, OwnedValue>, key: &str) -> Option<T> {
    values.get(key)?.try_clone().ok()?.try_into().ok()
}

fn capable(properties: &HashMap<String, OwnedValue>, action: &str) -> bool {
    if field::<bool>(properties, "CanControl") != Some(true) {
        return false;
    }
    match action {
        "next" => field::<bool>(properties, "CanGoNext") == Some(true),
        "previous" => field::<bool>(properties, "CanGoPrevious") == Some(true),
        "play-pause" => {
            let playing =
                field::<String>(properties, "PlaybackStatus").as_deref() == Some("Playing");
            field::<bool>(properties, if playing { "CanPause" } else { "CanPlay" }) == Some(true)
        }
        _ => false,
    }
}

fn playing(properties: &HashMap<String, OwnedValue>) -> bool {
    field::<String>(properties, "PlaybackStatus").as_deref() == Some("Playing")
}
fn eligible_name(name: &str) -> bool {
    name.starts_with("org.mpris.MediaPlayer2.") && name != "org.mpris.MediaPlayer2.playerctld"
}

mod players;
async fn dispatch(action: &str) -> Result<bool> {
    let connection = zbus::Connection::session()
        .await
        .map_err(|e| e.to_string())?;
    let candidates = players::candidates(&connection, action).await?;
    let method = match action {
        "next" => "Next",
        "previous" => "Previous",
        _ => "PlayPause",
    };
    for (_, _, owner) in candidates {
        let player = zbus::Proxy::new(&connection, owner.as_str(), PATH, PLAYER)
            .await
            .map_err(|e| e.to_string())?;
        match tokio::time::timeout(Duration::from_secs(2), player.call::<_, _, ()>(method, &()))
            .await
        {
            Ok(Ok(())) => return Ok(true),
            Ok(Err(error)) if missing(&error) => continue,
            Ok(Err(error)) => return Err(error.to_string()),
            Err(_) => return Err("Media command timed out".into()),
        }
    }
    Ok(false)
}

fn missing(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, _, _) => [
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.NameHasNoOwner",
            "org.freedesktop.DBus.Error.UnknownObject",
        ]
        .contains(&name.as_str()),
        _ => false,
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 1 || !["play-pause", "next", "previous"].contains(&args[0].as_str()) {
        eprintln!("Usage: lumen-media-key play-pause|next|previous");
        std::process::exit(2);
    }
    match tokio::time::timeout(Duration::from_secs(8), dispatch(&args[0])).await {
        Ok(Ok(_)) => (),
        Ok(Err(error)) => {
            eprintln!("Media command failed: {error}");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("Media command failed: session timeout");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests;
