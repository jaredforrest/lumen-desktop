//! Shared native compositor, Overview, pointer, keyboard, and backend harness.
#[path = "../../fixture-support/checked_group.rs"]
mod checked_group;
mod application;
mod calendar_detail_typography;
mod desktop_typography;
mod display;
mod display_recovery;
mod dock_motion;
mod dock_offer;
mod essential_dialog;
mod folder_stack;
mod histogram;
mod launcher_typography;
mod lifecycle;
mod live_overlay;
mod minimized_dock;
mod overview_typography;
mod owned_geometry;
mod owned_inactive;
mod physical_keyboard;
mod pointer_retirement;
mod reduced_motion;
mod resize_hit_targets;
mod screen_saver_queue;
mod semantic_state;
mod shared_control_typography;
mod typography;
mod utility_typography;
mod window_controls;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

mod support;
use support::*;
mod process;
use process::*;
mod options;
mod scenarios;
use options::Options;
mod context;
use context::Context;
mod compositor;
mod controls;
mod environment;
mod session;
use session::setup;
fn capture_settings() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    need(
        args.len() == 3 && args[1] == "spaces",
        "Unexpected display settings capture",
    )?;
    let value: Value = serde_json::from_str(&args[2])?;
    let target = env::var("LUMEN_DISPLAY_SETTINGS_CAPTURE")?;
    let mut file = OpenOptions::new().create(true).append(true).open(target)?;
    writeln!(file, "{}", json!({"section":"spaces","value":value}))?;
    println!("{}", json!({"ok":true}));
    Ok(())
}
fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("captured-directory-facts") {
        use std::os::unix::fs::MetadataExt;
        let target = PathBuf::from(env::args_os().nth(2).ok_or("Missing captured directory")?);
        let facts = fs::metadata(target)?;
        println!(
            "{}",
            json!([
                facts.dev().to_string(),
                facts.ino().to_string(),
                facts.mode().to_string(),
                facts.size().to_string(),
                (facts.mtime() as i128 * 1_000_000_000 + facts.mtime_nsec() as i128).to_string(),
                (facts.ctime() as i128 * 1_000_000_000 + facts.ctime_nsec() as i128).to_string()
            ])
        );
        return Ok(());
    }
    if env::args_os()
        .next()
        .and_then(|path| PathBuf::from(path).file_name().map(|name| name.to_owned()))
        .is_some_and(|name| name == "lumen-screen-saver")
    {
        return screen_saver_queue::provider();
    }
    if env::args().nth(1).as_deref() == Some("screen-saver-release") {
        return screen_saver_queue::release();
    }
    if env::args().nth(1).as_deref() == Some("set") {
        return capture_settings();
    }
    if env::args_os()
        .next()
        .and_then(|p| PathBuf::from(p).file_name().map(|n| n.to_owned()))
        .is_some_and(|name| name == "lumen-window-pair" || name == "lumen-display-settings")
    {
        return essential_dialog::provider();
    }
    let opt = Options::parse()?;
    let scenario = opt.scenario.clone();
    let run = scenarios::lookup(&scenario)?.run;
    let mut ctx = setup(opt)?;
    run(&mut ctx)
}

fn configure_enlarged_controls(ctx: &mut Context) -> Result<()> {
    for (key, value) in [
        ("LUMEN_UNIFIED_OWNED_HEADERS", "1"),
        ("LUMEN_NATIVE_WINDOW_CONTROLS", "0"),
        ("LUMEN_NATIVE_WINDOW_ACTIONS", "0"),
        ("LUMEN_FILE_SERVICE", "0"),
        ("LUMEN_LAUNCH_SCOPES", "0"),
        ("LUMEN_NEARBY_SHARING_PROVIDER", ""),
    ] {
        ctx.vars.insert(key.into(), value.into());
    }
    let palette = load(&ctx.repo.join("res/lumen-desktop/appearance/palette.json"))?;
    save(
        &ctx.root.0.join("appearance.json"),
        &json!({"font":palette["font"],"palette":palette["light"],
        "preferences":{"textScale":1.5,"reduceMotion":true,"reduceTransparency":true}}),
    )
}
