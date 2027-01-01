//! Software rendered production MenuCard text at every supported text scale.
#[path = "../../../fixture-support/private_runtime.rs"]
mod private_runtime;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn need(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.into().into())
    }
}
#[path = "../offscreen.rs"]
mod offscreen;
use offscreen::*;
fn ink(path: &Path, item: &Value) -> Result<usize> {
    let decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes)?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err("Expected RGB menu capture".into()),
    };
    let (x, y, width, height, target) = text_region(item, &info)?;
    let mut count = 0;
    for row in y..y + height {
        for col in x..x + width {
            let start = (row * info.width as usize + col) * channels;
            let pixel = &bytes[start..start + 3];
            if pixel.iter().zip(target).all(|(a, b)| a.abs_diff(b) < 30) {
                count += 1;
            }
        }
    }
    need(
        count >= 4 && count < width * height * 7 / 10,
        "Menu label has no bounded visible ink",
    )?;
    Ok(count)
}

fn text_region(
    item: &Value,
    info: &png::OutputInfo,
) -> Result<(usize, usize, usize, usize, [u8; 3])> {
    let rect = &item["rect"];
    let x = rect["x"].as_f64().ok_or("text x")?.round().max(0.) as usize;
    let y = rect["y"].as_f64().ok_or("text y")?.round().max(0.) as usize;
    let width = rect["width"].as_f64().ok_or("text width")?.round().max(0.) as usize;
    let height = rect["height"]
        .as_f64()
        .ok_or("text height")?
        .round()
        .max(0.) as usize;
    need(
        width > 0
            && height > 0
            && x + width <= info.width as usize
            && y + height <= info.height as usize,
        "Text crop outside menu capture",
    )?;
    let colour = item["color"].as_str().ok_or("text colour")?;
    let rgb = &colour[colour.len() - 6..];
    let target = [
        u8::from_str_radix(&rgb[0..2], 16)?,
        u8::from_str_radix(&rgb[2..4], 16)?,
        u8::from_str_radix(&rgb[4..6], 16)?,
    ];
    Ok((x, y, width, height, target))
}
fn run(launcher: &Path, font_config: &Path, output: &Path) -> Result<()> {
    need(!output.exists(), "Output path already exists")?;
    fs::create_dir_all(output)?;
    let vars = launcher_env(launcher)?;
    let assets = PathBuf::from(
        vars.get("LUMEN_DESKTOP_ASSETS")
            .ok_or("Packaged assets unavailable")?,
    );
    copy_tree(&assets.join("shell"), &output.join("desktop"))?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let cases = (0..2)
        .flat_map(|mode| ["light", "dark"].get(mode).copied())
        .flat_map(|mode| {
            [380, 700].into_iter().flat_map(move |width| {
                [1., 1.15, 1.3, 1.5]
                    .into_iter()
                    .map(move |scale| json!({"mode":mode,"width":width,"scale":scale}))
            })
        })
        .collect::<Vec<_>>();
    let fixture = include_str!("../../menu-typography.qml")
        .replace("@CASES@", &serde_json::to_string(&cases)?)
        .replace("@PALETTES@", &palette.to_string())
        .replace(
            "@OUTPUT@",
            &Value::String(output.display().to_string()).to_string(),
        );
    let qml = output.join("fixture.qml");
    fs::write(&qml, fixture)?;
    let private_runtime = private_runtime::PrivateRuntime::new()?;
    let environment = environment(output, vars, font_config, private_runtime.path(), &palette)?;
    let (text, runtime_ipc_bytes) = render(output, &qml, environment, &private_runtime)?;
    report(output, &text, runtime_ipc_bytes)
}
const TIMEOUT: u64 = 35;
const TIMEOUT_ERROR: &str = "Menu typography QML timed out";
const FAILURE: &str = "MENU_TEXT_FAILURE";
const LABEL: &str = "Menu";
fn configure_provider(_: &Path, environment: &mut BTreeMap<String, String>) -> Result<()> {
    environment.insert("QT_LINUX_ACCESSIBILITY_ALWAYS_ON".into(), "0".into());
    Ok(())
}
fn report(output: &Path, text: &str, runtime_ipc_bytes: usize) -> Result<()> {
    let line = text
        .lines()
        .find_map(|line| line.split_once("MENU_TEXT_RESULT ").map(|(_, value)| value))
        .ok_or("Missing menu text result")?;
    let mut records: Vec<Value> = serde_json::from_str(line)?;
    need(records.len() == 16, "Expected 16 menu cases")?;
    for row in &mut records {
        let capture = PathBuf::from(row["capture"].as_str().ok_or("capture")?);
        for name in ["label", "shortcut"] {
            let pixels = ink(&capture, &row[name])?;
            row[name]["ink"] = json!(pixels);
        }
    }
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"cases":records,"runtimeIpcBytes":runtime_ipc_bytes}),
        )?,
    )?;
    Ok(())
}
fn main() -> Result<()> {
    let mut launcher = None;
    let mut font_config = None;
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("--launcher value")?))
            }
            Some("--font-config") => {
                font_config = Some(PathBuf::from(args.next().ok_or("--font-config value")?))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("--output value")?)),
            _ => return Err("Unknown menu typography option".into()),
        }
    }
    run(
        &launcher.ok_or("--launcher required")?,
        &font_config.ok_or("--font-config required")?,
        &output.ok_or("--output required")?,
    )
}
