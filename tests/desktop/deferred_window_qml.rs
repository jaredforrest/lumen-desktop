//! Check deferred windows and complete application-entry snapshots in real QML.
mod private_qml_root;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration};

unsafe extern "C" { fn kill(pid: i32, signal: i32) -> i32; }

#[test]
fn deferred_window() {
    let root = private_qml_root::create().unwrap();
    let result = (|| {
        let source_path = std::path::Path::new(file!()).canonicalize()?;
        let shell = source_path.parent().unwrap().parent().unwrap().parent().unwrap().join("res/lumen-desktop/shell");
        fs::write(root.join("TestWindow.qml"), "import QtQuick\nimport Quickshell\nFloatingWindow { required property int token; visible:false; implicitWidth:80; implicitHeight:80; property int uses:0; function touch(){uses++;} }\n")?;
        fs::write(root.join("TestPanel.qml"), "import QtQuick\nRectangle { required property int token; width:parent?parent.width/2:0; height:20; property int uses:0; function touch(){uses++;} }\n")?;
        fs::write(
            root.join("shell.qml"),
            include_str!("deferred_window_fixture.qml").replace("LUMEN_ASSETS", &format!("file:{}", shell.display()))
                .replace("TEST_DESKTOP_ENTRY", root.join("data/applications/fixture-0.desktop").to_str().unwrap())
                .replace("TEST_PANEL", &format!("file:{}/TestPanel.qml", root.display()))
                .replace("TEST_WINDOW", &format!("file:{}/TestWindow.qml", root.display())),
        )?;
        let runtime = root.join("runtime");
        fs::create_dir(&runtime)?;
        fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700))?;
        let home = root.join("home");
        fs::create_dir(&home)?;
        let applications = root.join("data/applications");
        fs::create_dir_all(&applications)?;
        for index in 0..30 {
            fs::write(applications.join(format!("fixture-{index}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName=Fixture {index}\nExec=true\n"))?;
        }
        let mut child = Command::new("quickshell")
            .args(["-p", root.to_str().unwrap()])
            .process_group(0)
            .env("HOME", home)
            .env("XDG_RUNTIME_DIR", runtime)
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("QT_QPA_PLATFORMTHEME", "")
            .env("QT_QUICK_BACKEND", "software")
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_DATA_DIRS", root.join("data"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env("QT_ACCESSIBILITY", "0")
            .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "0")
            .env("NO_AT_BRIDGE", "1")
            .env("GTK_A11Y", "none")
            .env("DBUS_SYSTEM_BUS_ADDRESS", format!("unix:path={}/no-system", root.display()))
            .env("PULSE_SERVER", format!("unix:{}/no-audio", root.display()))
            .env("PIPEWIRE_REMOTE", "no-pipewire")
            .env_remove("AT_SPI_BUS_ADDRESS")
            .env_remove("WAYLAND_DISPLAY")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        for _ in 0..1000 {
            if child.try_wait()?.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        unsafe { kill(-(child.id() as i32), 9); }
        let output = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}\n{stderr}");
        assert!(
            output.status.success()
                && combined.contains("DEFERRED_WINDOW_PASS")
                && !["DEFERRED_WINDOW_FAIL", "Failed to load", "TypeError:", "ReferenceError:"]
                    .iter()
                    .any(|marker| combined.contains(marker)),
            "quickshell status: {}\n{combined}",
            output.status
        );
        Ok::<(), std::io::Error>(())
    })();
    fs::remove_dir_all(root).unwrap();
    result.unwrap();
}
