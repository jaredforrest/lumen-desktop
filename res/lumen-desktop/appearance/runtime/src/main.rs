//! Location-aware solar appearance and declarative desktop preferences.
use chrono::{DateTime, Datelike, LocalResult, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Europe::London;
use serde_json::{Value, json};
use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const PALETTE: &str = include_str!("../../palette.json");
const LAUNCHER: &str = include_str!("../../launcher.rasi.in");
const ACCENTS: &[(&str, &str, &str)] = &[
    ("blue", "#0066d6", "#0a64d0"),
    ("purple", "#a855c7", "#bf5af2"),
    ("pink", "#d94382", "#ff6482"),
    ("red", "#df3038", "#ff453a"),
    ("orange", "#b65c00", "#ff9f0a"),
    ("yellow", "#947500", "#ffd60a"),
    ("green", "#248a3d", "#30d158"),
    ("graphite", "#707078", "#98989f"),
];

#[derive(Default)]
struct Args {
    mode: Option<String>,
    at: Option<String>,
    state_dir: Option<PathBuf>,
    print_only: bool,
    no_desktop: bool,
    settings: bool,
    set: Option<(String, String)>,
    set_search: Option<(String, String)>,
    set_notifications: Option<(String, String)>,
    set_control_centre: Option<(String, String)>,
    set_windows: Option<(String, String)>,
    set_desktop: Option<(String, String)>,
    set_menu_bar: Option<(String, String)>,
}

mod arguments;
mod daylight;
mod desktop;
mod palette;
mod preferences;
mod validation;
use arguments::arguments;
use daylight::{location, parsed_time, solar};
use desktop::apply;
use palette::resolve_palette;
use preferences::{Preferences, output};
use validation::valid_option;
#[cfg(test)]
mod tests;
fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if fs::read_to_string(path).ok().as_deref() == Some(contents) {
        return Ok(());
    }
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temporary = path.with_extension(format!("tmp-{}-{nonce}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    file.write_all(contents.as_bytes())
        .map_err(|e| e.to_string())?;
    fs::rename(&temporary, path).map_err(|e| e.to_string())
}

fn execute() -> Result<(), String> {
    let mut args = arguments()?;

    let (state, _lock) = lock_state(&mut args)?;
    let data = resolve(&args)?;
    if args.print_only {
        println!("{data}");
        return Ok(());
    }
    let editing = args.editing();
    if args.settings && !editing {
        println!("{}", output(&data, None));
        return Ok(());
    }
    let mode = data["mode"].as_str().ok_or("Invalid appearance mode")?;
    let (previous, warnings) = apply(&state, &args, &data, mode)?;
    if editing {
        println!("{}", output(&data, Some(warnings.join("; "))));
    } else if previous["mode"] != mode {
        let sunset = data["sunset"].as_str().ok_or("Invalid sunset")?;
        println!("Appearance: {mode} local sunset: {sunset}");
    }
    Ok(())
}
fn lock_state(args: &mut Args) -> Result<(PathBuf, fs::File), String> {
    let state = args.state_dir.take().unwrap_or_else(|| {
        env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/state")
            })
            .join("lumen-desktop")
    });
    fs::create_dir_all(&state).map_err(|e| e.to_string())?;
    let lock = OpenOptions::new()
        .create(true)
        .append(true)
        .open(state.join(".appearance.lock"))
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err("Cannot lock appearance state".into());
    }

    Ok((state, lock))
}
fn resolve(args: &Args) -> Result<Value, String> {
    let Preferences {
        prefs,
        search,
        notifications,
        control,
        menu,
        windows,
        desktop,
    } = preferences::load(args)?;
    let (zone, latitude, longitude, city) = location();
    let now = parsed_time(args.at.as_deref(), zone)?;
    let (solar_mode, sunrise, sunset) = solar(now, latitude, longitude);
    let source = args
        .mode
        .as_deref()
        .or_else(|| prefs["mode"].as_str())
        .unwrap_or("auto");
    let mode = if source == "auto" {
        solar_mode.as_str()
    } else {
        source
    };
    let palettes: Value = serde_json::from_str(PALETTE).map_err(|e| e.to_string())?;
    let colors = resolve_palette(&palettes, mode, &prefs)?;
    let data = json!({"mode":mode,"source":source,"location":city,"timezone":zone.name(),
            "utcOffsetSeconds":now.offset().fix().local_minus_utc(),
        "font":palettes["font"],"palette":colors,"preferences":prefs,"searchPreferences":search,
        "notificationsPreferences":notifications,"controlCentrePreferences":control,
        "menuBarPreferences":menu,"windowsPreferences":windows,"desktopPreferences":desktop,
        "sunrise":sunrise,"sunset":sunset});
    Ok(data)
}
fn main() {
    let probe: Vec<String> = env::args().skip(1).collect();
    if probe
        .first()
        .is_some_and(|item| item == "--resolve-palette")
    {
        let result = (|| {
            if probe.len() != 4
                || !["light", "dark", "black"].contains(&probe[1].as_str())
                || !["true", "false"].contains(&probe[3].as_str())
            {
                return Err("Expected mode, accent and contrast flag".to_string());
            }
            let palettes: Value = serde_json::from_str(PALETTE).map_err(|e| e.to_string())?;
            resolve_palette(
                &palettes,
                &probe[1],
                &json!({"accent":probe[2],"increaseContrast":probe[3] == "true"}),
            )
        })();
        match result {
            Ok(colors) => println!("{colors}"),
            Err(error) => {
                println!("{}", json!({"error":error}));
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(error) = execute() {
        println!("{}", json!({"error":error}));
        std::process::exit(1);
    }
}
