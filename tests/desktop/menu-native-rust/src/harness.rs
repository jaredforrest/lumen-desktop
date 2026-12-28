use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub fn pause(milliseconds: u64) {
    thread::sleep(Duration::from_millis(milliseconds));
}
pub fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
pub fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error.to_string(),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Timed out: {label}: {last}")));
        }
        pause(50);
    }
}
pub fn wait_true(label: &str, mut probe: impl FnMut() -> Result<bool>) -> Result<()> {
    wait(label, || Ok(probe()?.then_some(())))
}
mod launch;
mod options;
mod session;
pub use launch::Managed;
mod access;
mod input;
mod setup;
use launch::{copy_tree, launcher_environment, resolve};
pub use session::private_session;
pub struct Options {
    pub scenario: String,
    pub output: PathBuf,
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub pointer_tool: PathBuf,
    pub atspi: PathBuf,
    pub exporter: Option<PathBuf>,
    pub effects: bool,
    pub inside: bool,
}
pub fn write_result(output: &Path, checks: Vec<&str>, mut extras: Value) -> Result<()> {
    extras["passed"] = json!(true);
    extras["checks"] = json!(checks);
    save(&output.join("result.json"), &extras)
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Reference(pub String, pub OwnedObjectPath);
#[derive(Clone)]
pub struct Row {
    pub reference: Reference,
    pub name: String,
    pub role: String,
    pub showing: bool,
    pub enabled: bool,
    pub focused: bool,
    pub checked: bool,
}
impl Row {
    pub fn json(&self) -> Value {
        json!({"name": self.name, "role": self.role, "showing":self.showing,"enabled":self.enabled,"focused":self.focused,"checked":self.checked})
    }
}
pub struct Fixture {
    pub options: Options,
    pub vars: BTreeMap<String, String>,
    pub runtime: PathBuf,
    pub shell: PathBuf,
    pub session: Connection,
    pub a11y: Connection,
    pub processes: Vec<Managed>,
    pub pointer: usize,
}
pub fn name_owned(connection: &Connection, name: &str) -> Result<bool> {
    let proxy = Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(proxy.call("NameHasOwner", &(name,))?)
}
pub fn first_file(root: &Path, prefix: &str, suffix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(root)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with(prefix) && !name.ends_with(suffix)
            })
        }))
}
mod patch;
use patch::{replace_once, replace_text};
impl Fixture {
    fn instrument(&self) -> Result<()> {
        self.instrument_menu()?;
        let scene = self.shell.join("shell.qml");
        let mut content = fs::read_to_string(&scene)?;
        content = replace_text(
            &content,
            "SettingsState {id:settingsState;active:settingsWindow.visible}",
            "SettingsState {id:settingsState;active:false}",
        )?;
        if self.options.scenario == "menubar" {
            content = replace_text(
                &content,
                "function sessionAction(action){claimPopup(\"\");sessionOptions.show(action);focusOwnedWindow(\"Session Options\");}",
                "function sessionAction(action){menuFixtureSessions=menuFixtureSessions.concat([action]);}",
            )?;
            content = replace_text(
                &content,
                "function filesAction(action){",
                "function filesAction(action){menuFixtureFileActions=menuFixtureFileActions.concat([{action:action,target:root.filesWindow===root.menuFixtureFirstFiles?\"first\":\"second\"}]);",
            )?;
            content = replace_text(
                &content,
                "function focusWindow(window) {",
                "function focusWindow(window) {\n        if(window)menuFixtureFocus=menuFixtureFocus.concat([window.appId]);",
            )?;
        } else {
            content = replace_text(
                &content,
                "function sessionAction(action){claimPopup(\"\");sessionOptions.show(action);focusOwnedWindow(\"Session Options\");}",
                "function sessionAction(action){throw Error(\"Unexpected session command in keyboard fixture\");}",
            )?;
        }
        let split = content
            .rfind('}')
            .ok_or("Shell root missing closing brace")?;
        let fragment = if self.options.scenario == "menubar" {
            include_str!("../menubar.qml.inc")
        } else {
            include_str!("../keyboard.qml.inc")
        };
        content.insert_str(split, fragment);
        fs::write(scene, content)?;
        Ok(())
    }
    fn instrument_menu(&self) -> Result<()> {
        let bridge = self.shell.join("GlobalMenu.qml");
        replace_once(
            &bridge,
            "id: bridge",
            "id: bridge\n        stderr:SplitParser {onRead:line=>console.warn(\"Bridge fixture: \",line)}",
        )?;
        if self.options.scenario == "keyboard" {
            replace_once(
                &self.shell.join("MenuBar.qml"),
                "id: bar",
                "id: bar\n function fixtureMenuText(){let rows=[];function walk(item){if(item.text && item.font && item.visible)rows.push({text:item.text,size:item.font.pixelSize,width:item.width,naturalWidth:item.implicitWidth,truncated:!!item.truncated});for(const child of item.children || [])walk(child);}walk(popupContents);return {scale:Theme.textScale,rows:rows};}",
            )?;
            replace_once(
                &self.shell.join("MenuCard.qml"),
                "hover:r.pointerInside",
                "hover:r.pointerInside,text:r.children.filter(c=>c.text && c.font).map(c=>({text:c.text,size:c.font.pixelSize,width:c.width,naturalWidth:c.implicitWidth,truncated:!!c.truncated}))",
            )?;
        }
        Ok(())
    }
}
