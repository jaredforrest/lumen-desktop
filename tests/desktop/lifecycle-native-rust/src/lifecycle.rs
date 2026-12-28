use crate::harness::{Fixture, Options, Result, read, require, save, wait, wait_true};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
const APP_ID: &str = "org.example.Lifecycle";
fn state(f: &Fixture) -> Result<Value> {
    f.state("lifecycleAudit", "last-lifecycle.json")
}
fn app_state(f: &Fixture) -> Result<Value> {
    read(&f.options.output.join("client-state.json"))
}
fn app(f: &Fixture, count: Option<i64>, zero: bool) -> Result<Option<Value>> {
    Ok(state(f)?["apps"].as_array().and_then(|apps| {
        apps.iter()
            .find(|app| {
                app["appId"] == APP_ID
                    && app["zeroWindows"] == zero
                    && count.is_none_or(|count| app["windowCount"] == count)
            })
            .cloned()
    }))
}
fn painted_zero(f: &Fixture, name: &str) -> Result<bool> {
    let image = f.options.output.join(name);
    f.call("grim", &[image.to_str().ok_or("Image path UTF-8")?])?;
    let file = fs::File::open(image)?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels)?;
    require(
        info.width > 720 && info.height > 500,
        "Zero-window capture too small",
    )?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return Err("Zero-window capture is not RGB".into()),
    };
    let offset = (500 * info.width as usize + 720) * channels;
    Ok(pixels[offset..offset + 3]
        .iter()
        .map(|byte| *byte as u32)
        .sum::<u32>()
        < 80)
}
fn clean_shell(f: &Fixture) -> Result<()> {
    for name in ["desktop.log", "desktop-restarted.log"] {
        let log = fs::read_to_string(f.options.output.join(name))?;
        for error in [
            "TypeError:",
            "ReferenceError:",
            "Failed to load configuration",
        ] {
            require(!log.contains(error), format!("Shell error {error}: {log}"))?;
        }
    }
    Ok(())
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (qml, desktop) = running::launch_desktop(&mut f)?;
    let client = f.sibling("lifecycle-client")?;
    let output = f.options.output.display().to_string();
    let first_client = f.launch(&client, &[&output], "client.log")?;
    let instance_ids = running::initial_state(&mut f)?;
    running::hide_windows(&mut f, first_client, &instance_ids)?;
    running::restart_observer(&mut f, first_client, &instance_ids)?;
    running::restart_shell(&mut f, desktop, first_client, &qml, &instance_ids)?;
    running::reopen(&mut f, first_client, &instance_ids)?;
    quit::cancel(&mut f, first_client)?;
    quit::save_documents(&mut f, first_client)?;
    quit::discard(&mut f, &client, &output, &instance_ids)?;
    clean_shell(&f)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":[
            "actual native compositor process identity",
            "pidfd-retained zero-window process",
            "observer restart recovers same validated zero-window process",
            "shell restart retains Dock/switcher identity without native windows",
            "Dock running entry retained without windows",
            "switcher zero-window item and activation reopen same process",
            "advertised GTK Quit action only",
            "dirty two-document cancel preserves process/data",
            "explicit save Quit commits both synthetic documents",
            "actual process exit removes running indicator/state",
            "separate instance explicit discard does not write documents"
        ]}),
    )?;
    Ok(())
}
mod quit;
mod running;
