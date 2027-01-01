//! Pixel parity and fallbacks for the build-time reference icon cache.
mod icon_cache_setup;
mod private_qml_root;
use icon_cache_setup::prepare;
#[path = "offscreen_transport.rs"]
mod transport;
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}
fn pixels(path: &Path) -> Vec<u8> {
    let result = Command::new("magick")
        .arg(path)
        .args(["-alpha", "on", "-depth", "8", "rgba:-"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "PNG decode: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        result.stdout.len(),
        192 * 192 * 4,
        "Icon dimensions changed"
    );
    result.stdout
}
#[test]
fn cached_icons_preserve_pixels_dates_and_fallbacks() {
    let assets =
        PathBuf::from(std::env::var("LUMEN_TEST_ASSETS").expect("Packaged assets are required"));
    let root = private_qml_root::create().unwrap();
    let (files, cache_json) = prepare(&assets, &root);
    render(&root, cache_json, files.len());
    compare_pixels(&root, &files);
    std::fs::remove_dir_all(root).unwrap();
}
fn render(root: &Path, cache_json: String, count: usize) {
    let mut command = transport::quickshell(root);
    command
        .args(["--no-duplicate", "--path", root.to_str().unwrap()])
        .env("XDG_STATE_HOME", root.join("state"))
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system", root.display()),
        )
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
        .env("PIPEWIRE_REMOTE", "absent")
        .env("PULSE_SERVER", format!("unix:{}/absent", root.display()));
    let mut child = command
        .env("LUMEN_REFERENCE_ICON_CACHE", cache_json)
        .env_remove("SWAYSOCK")
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(20));
    }
    unsafe {
        kill(-(child.id() as i32), 9);
    }
    let output = child.wait_with_output().unwrap();
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success()
            && log.contains(&format!("ICON_CACHE_PASS {}", count))
            && !["ICON_CACHE_FAIL", "TypeError:", "ReferenceError:"]
                .iter()
                .any(|marker| log.contains(marker)),
        "{log}\nArtifacts: {}",
        root.display()
    );
}
fn compare_pixels(root: &Path, files: &[PathBuf]) {
    for index in 0..files.len() {
        let raw = pixels(&root.join(format!("raw-{index}.png")));
        let cache = pixels(&root.join(format!("cache-{index}.png")));
        for (a, b) in raw.chunks_exact(4).zip(cache.chunks_exact(4)) {
            assert!(
                a[3].abs_diff(b[3]) <= 1,
                "Alpha changed: {}",
                files[index].display()
            );
            for channel in 0..3 {
                let left = u16::from(a[channel]) * u16::from(a[3]) / 255;
                let right = u16::from(b[channel]) * u16::from(b[3]) / 255;
                assert!(
                    left.abs_diff(right) <= 2,
                    "Icon pixels changed: {} (artifacts {})",
                    files[index].display(),
                    root.display()
                );
            }
        }
    }
}
