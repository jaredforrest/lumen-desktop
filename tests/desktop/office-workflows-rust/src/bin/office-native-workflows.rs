//! Private installed office windows with compositor focus and physical input.
use lumen_office_workflows::{
    Result, control::Control, corpus, ensure, error, formats, keyboard::PhysicalKeyboard, live,
    rasters,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use zbus::blocking::Proxy;
#[path = "office-native-workflows/atspi.rs"]
mod atspi;
#[path = "office-native-workflows/history.rs"]
mod history;
#[path = "office-native-workflows/provider_history.rs"]
mod provider_history;

fn fail(message: impl Into<String>) -> Box<dyn std::error::Error> {
    error(message)
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(30);
    let mut last = String::new();
    loop {
        match probe() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => {}
            Err(e) => last = e.to_string(),
        }
        if Instant::now() >= end {
            return Err(fail(format!(
                "Office readiness condition timed out: {label}: {last}"
            )));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
fn number(value: &Value) -> Result<f64> {
    value
        .as_f64()
        .ok_or_else(|| fail(format!("Expected number: {value}")))
}
fn nodes<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(node);
    for field in ["nodes", "floating_nodes"] {
        if let Some(children) = node[field].as_array() {
            for child in children {
                nodes(child, out);
            }
        }
    }
}
#[path = "office-native-workflows/dependencies.rs"]
mod dependencies;
use dependencies::{executable, immutable_input};
fn sha(path: &Path) -> Result<String> {
    formats::digest(path)
}

use parameters::{Arguments, Options};

#[path = "office-native-workflows/arguments.rs"]
mod arguments;
#[path = "office-native-workflows/editing.rs"]
mod editing;
#[path = "office-native-workflows/environment.rs"]
mod environment;
#[path = "office-native-workflows/input.rs"]
mod input;
#[path = "office-native-workflows/invocation.rs"]
mod invocation;
#[path = "office-native-workflows/isolation.rs"]
mod isolation;
#[path = "office-native-workflows/options.rs"]
mod options;
#[path = "office-native-workflows/validation.rs"]
mod validation;
#[path = "office-native-workflows/windows.rs"]
mod windows;
use isolation::outer;
struct Managed(Child);
impl Managed {
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
            let end = Instant::now() + Duration::from_secs(5);
            while self.0.try_wait().ok().flatten().is_none() {
                if Instant::now() >= end {
                    unsafe {
                        libc::killpg(self.0.id() as i32, libc::SIGKILL);
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(30));
            }
            let _ = self.0.wait();
        }
    }
}
struct Native {
    options: Options,
    env: BTreeMap<String, String>,
    processes: Vec<Managed>,
    keyboard: Option<PhysicalKeyboard>,
    control: Option<Control>,
    pointer: Option<usize>,
    facts: Value,
    checks: Vec<String>,
    source: PathBuf,
    window: Value,
    pid: i64,
    port: u16,
    chooser: Option<lumen_office_workflows::dialogs::Chooser>,
    a11y: Option<atspi::Atspi>,
}
impl Drop for Native {
    fn drop(&mut self) {
        self.keyboard.take();
        self.control.take();
        self.chooser.take();
        for child in self.processes.iter_mut().rev() {
            child.stop();
        }
    }
}
#[path = "office-native-workflows/display.rs"]
mod display;
#[path = "office-native-workflows/reopen.rs"]
mod reopen;
#[path = "office-native-workflows/scenarios.rs"]
mod scenarios;
#[path = "office-native-workflows/startup.rs"]
mod startup;
use scenarios::run;
#[path = "office-native-workflows/choosers.rs"]
mod choosers;
#[path = "office-native-workflows/conversion.rs"]
mod conversion;
#[path = "office-native-workflows/copy_export.rs"]
mod copy_export;
#[path = "office-native-workflows/dirty_close.rs"]
mod dirty_close;
#[path = "office-native-workflows/new_document.rs"]
mod new_document;
#[path = "office-native-workflows/ownership.rs"]
mod ownership;
#[path = "office-native-workflows/parameters.rs"]
mod parameters;
#[path = "office-native-workflows/pdf_copy.rs"]
mod pdf_copy;
#[path = "office-native-workflows/printing.rs"]
mod printing;
#[path = "office-native-workflows/provider_pdf.rs"]
mod provider_pdf;
#[path = "office-native-workflows/sheet_close.rs"]
mod sheet_close;
#[path = "office-native-workflows/slides_close.rs"]
mod slides_close;
#[path = "office-native-workflows/slides_pdf.rs"]
mod slides_pdf;
#[path = "office-native-workflows/viewer.rs"]
mod viewer;
#[path = "office-native-workflows/viewer_save.rs"]
mod viewer_save;
#[path = "office-native-workflows/writer_close.rs"]
mod writer_close;
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        let fixture = Native::new(options)?;
        run(fixture)
    } else {
        outer(options)
    }
}

#[cfg(test)]
#[path = "office-native-workflows/immutable_input_tests.rs"]
mod immutable_input_tests;
