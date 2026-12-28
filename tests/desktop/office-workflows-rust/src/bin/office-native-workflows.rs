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
fn immutable_input(path: &Path, directory: bool) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    ensure(
        path.starts_with("/nix/store") && if directory { path.is_dir() } else { path.is_file() },
        "Exact installed immutable input with the required file type is required",
    )?;
    Ok(path)
}
fn executable(path: &Path) -> Result<PathBuf> {
    let path = immutable_input(path, false)?;
    ensure(fs::metadata(&path)?.permissions().mode() & 0o111 != 0, "Installed executable permission required")?;
    Ok(path)
}
fn sha(path: &Path) -> Result<String> {
    formats::digest(path)
}

#[derive(Clone)]
struct Options {
    writer: PathBuf,
    sheet: PathBuf,
    slides: PathBuf,
    software_driver: PathBuf,
    sway: PathBuf,
    keyboard_tool: PathBuf,
    pointer_tool: PathBuf,
    output: PathBuf,
    source: PathBuf,
    app: String,
    effects: bool,
    close_probe: bool,
    new_saveas: bool,
    picker_ownership: bool,
    copy_export_probe: bool,
    history_probe: bool,
    copy_export_format: String,
    at_spi_prefix: Option<PathBuf>,
    document_probe: bool,
    pdf_output: bool,
    dialog_tools: Option<PathBuf>,
    pdf_viewer: Option<PathBuf>,
    xdg_tools: Option<PathBuf>,
    mime_data: Option<PathBuf>,
    pdf_tools: Option<PathBuf>,
    sheet_close_outcome: String,
    slides_close_outcome: String,
    writer_close_outcome: String,
    profiles_json: String,
    source_sha: String,
    inside: bool,
}
struct Arguments {
    writer: Option<PathBuf>,
    sheet: Option<PathBuf>,
    slides: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    sway: Option<PathBuf>,
    keyboard_tool: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    output: Option<PathBuf>,
    source: Option<PathBuf>,
    app: String,
    effects: bool,
    close_probe: bool,
    new_saveas: bool,
    picker_ownership: bool,
    copy_export_probe: bool,
    history_probe: bool,
    copy_export_format: String,
    at_spi_prefix: Option<PathBuf>,
    document_probe: bool,
    pdf_output: bool,
    dialog_tools: Option<PathBuf>,
    pdf_viewer: Option<PathBuf>,
    xdg_tools: Option<PathBuf>,
    mime_data: Option<PathBuf>,
    pdf_tools: Option<PathBuf>,
    sheet_close_outcome: String,
    slides_close_outcome: String,
    writer_close_outcome: String,
    profiles_json: String,
    source_sha: String,
    inside: bool,
}
#[path="office-native-workflows/validation.rs"]
mod validation;
#[path="office-native-workflows/options.rs"]
mod options;
#[path="office-native-workflows/arguments.rs"]
mod arguments;
#[path="office-native-workflows/isolation.rs"]
mod isolation;
#[path="office-native-workflows/environment.rs"]
mod environment;
#[path="office-native-workflows/windows.rs"]
mod windows;
#[path="office-native-workflows/input.rs"]
mod input;
#[path="office-native-workflows/editing.rs"]
mod editing;
#[path="office-native-workflows/invocation.rs"]
mod invocation;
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
impl Native {
    fn start(&mut self) -> Result<String> {
        let corpus = corpus::create()?;
        let actions = match self.options.app.as_str() {
            "writer" => &corpus.writer,
            "sheet" => &corpus.grid,
            _ => &corpus.deck,
        };
        let mut args = vec!["run".to_owned()];
        for (name, params) in actions {
            args.extend([
                "--cmd".into(),
                format!("{name}={}", serde_json::to_string(params)?),
            ]);
        }
        args.extend([
            if self.options.app == "sheet" {
                "--out".into()
            } else {
                "--save".into()
            },
            self.source.display().to_string(),
        ]);
        let log = File::create(self.out("create.log"))?;
        let status = Command::new(self.options.cli())
            .args(&args)
            .env_clear()
            .envs(&self.env)
            .stdout(log.try_clone()?)
            .stderr(log)
            .status()?;
        ensure(
            status.success(),
            "Installed provider corpus creation failed",
        )?;
        ensure(
            formats::package_kind(&self.source) == self.options.extension(),
            "Native source container mismatch",
        )?;
        let before = sha(&self.source)?;
        self.set_fact("originalSha256", json!(before));
        fs::write(
            self.out("sway.conf"),
            "output HEADLESS-1 resolution 1440x1000\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
        )?;
        let sway = self.options.sway.display().to_string();
        self.launch(
            &sway,
            &[
                "-d",
                "--unsupported-gpu",
                "-c",
                self.out("sway.conf").to_str().ok_or("Sway config path")?,
            ],
            "sway",
            false,
        )?;
        wait("private compositor IPC", || {
            Ok(Path::new("/run/fixture/sway.sock").exists().then_some(()))
        })?;
        let display = wait("private display", || {
            Ok(fs::read_dir("/run/fixture")?
                .filter_map(|row| row.ok().map(|row| row.path()))
                .find(|path| {
                    path.file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with("wayland-"))
                        && path
                            .metadata()
                            .is_ok_and(|metadata| metadata.file_type().is_socket())
                }))
        })?;
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Display name")?
                .to_string_lossy()
                .into_owned(),
        );
        if let Some(manifest) = &self.options.dialog_tools {
            let chooser = lumen_office_workflows::dialogs::start(
                &mut self.env,
                manifest,
                &self.options.output,
            )?;
            self.set_fact("privateChooser", chooser.facts.clone());
            self.chooser = Some(chooser);
        }
        if self.options.copy_export_probe || self.options.history_probe { self.start_atspi()?; }
        if let (Some(browser),Some(xdg),Some(mime))=(&self.options.pdf_viewer,&self.options.xdg_tools,&self.options.mime_data) {
            let helper=env::current_exe()?.with_file_name("office-pdf-viewer");
            let facts=lumen_office_workflows::pdf_viewer::configure(&mut self.env,browser,xdg,mime,&helper)?;
            self.set_fact("pdfViewer",facts);
        }
        self.keyboard = Some(PhysicalKeyboard::start(
            &self.options.keyboard_tool,
            &self.env,
            &self.out("keyboard.log"),
        )?);
        let app = self.options.app_binary().display().to_string();
        let name = self.options.name();
        let source = self.source.display().to_string();
        self.launch(&app, &[&source], name, false)?;
        self.window = wait("exact profile child maps a native window", || self.native())?;
        self.pid = self.live_pid()?.ok_or("Native PID missing")?;
        ensure(
            self.window["pid"] == self.pid,
            "Profile PID differs from native window",
        )?;
        let stat = fs::read_to_string(format!("/proc/{}/stat", self.pid))?;
        let process_start = stat
            .rsplit_once(") ")
            .ok_or("Process stat malformed")?
            .1
            .split_whitespace()
            .nth(19)
            .ok_or("Process start missing")?
            .to_owned();
        let executable = fs::read_link(format!("/proc/{}/exe", self.pid))?;
        self.set_fact("native",json!({"conId":self.window["id"],"pid":self.pid,"processStart":process_start,"executable":executable,"profileWrapperPid":self.processes.last().ok_or("Provider process")?.0.id()}));
        self.command(
            "swaymsg",
            &[&format!("[con_id={}]", self.window["id"]), "focus"],
        )?;
        wait("captured native focus", || {
            let tree = self.tree()?;
            let mut all = Vec::new();
            nodes(&tree, &mut all);
            Ok(all
                .iter()
                .any(|node| node["id"] == self.window["id"] && node["focused"] == true)
                .then_some(()))
        })?;
        wait("private live provider listener", || {
            Ok(self.listener().then_some(()))
        })?;
        let target = if self.options.app == "writer" {
            format!("127.0.0.1:{}", self.port)
        } else {
            self.port.to_string()
        };
        self.control = Some(Control::start(
            &[
                self.options.cli().display().to_string(),
                "mcp".into(),
                "--connect".into(),
                target,
            ],
            &self.out("control.log"),
            Some(&self.env),
        )?);
        let initialize = self
            .control
            .as_mut()
            .ok_or("Control unavailable")?
            .initialize()?;
        self.set_fact("initialize", initialize);
        let initial = self.control_command(if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        })?;
        self.set_fact("initialLiveDocument", initial.clone());
        let initial_text = serde_json::to_string(&initial)?;
        ensure(
            if self.options.app == "writer" {
                initial_text.contains(&source)
            } else if self.options.app == "sheet" {
                initial_text.contains("Summary")
            } else {
                initial_text.contains("Synthetic title")
            },
            "Live controller returned an unbound model",
        )?;
        self.checks.push(
            "Installed profile wrapper, exact native PID/conId and private live document agree"
                .into(),
        );
        Ok(before)
    }
    fn reopen_saved(&mut self) -> Result<()> {
        let saved_hash = sha(&self.source)?;
        let saved_facts = self.inspect()?;
        let before_live = live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            &self.options.app,
        )?;
        self.set_fact("beforeReopen", before_live.clone());
        let new_tool = match self.options.app.as_str() {
            "writer" => "new_document",
            "sheet" => "new_workbook",
            _ => "new_presentation",
        };
        self.tool(new_tool, None)?;
        let inspect = if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        };
        let cleared = self.control_command(inspect)?;
        ensure(
            cleared["path"] != self.source.display().to_string(),
            "New document did not detach saved document",
        )?;
        let open_tool = match self.options.app.as_str() {
            "writer" => "open_document",
            "sheet" => "open_workbook",
            _ => "open_presentation",
        };
        self.tool(open_tool, Some(json!({"path":self.source})))?;
        wait("GUI reopens exact saved path cleanly", || {
            let value = self
                .control
                .as_mut()
                .ok_or("Control unavailable")?
                .command(&self.options.app, inspect, None)?;
            Ok(
                (value["path"] == self.source.display().to_string() && value["dirty"] != true)
                    .then_some(value),
            )
        })?;
        let after_live = live::snapshot(
            self.control.as_mut().ok_or("Control unavailable")?,
            &self.options.app,
        )?;
        self.set_fact("afterReopen", after_live.clone());
        let diff = formats::differences(&before_live, &after_live);
        self.set_fact("nativeReopenDifferences", json!(diff));
        if !diff.is_empty() {
            save(
                &self.out("reopen-differences.json"),
                &json!({"before":before_live,"after":after_live,"differences":diff}),
            )?;
        }
        ensure(
            diff.is_empty(),
            "Native reopened document differs from saved live content",
        )?;
        ensure(
            sha(&self.source)? == saved_hash && self.inspect()? == saved_facts,
            "Reopen modified saved file",
        )?;
        self.screenshot("reopened.png")?;
        self.checks.push("Native app clears then reopens exact saved file; full text/structured provider projection and independent file facts agree".into());
        Ok(())
    }
    fn pointer_start(&mut self) -> Result<()> {
        if self.pointer.is_none() {
            let tool = self.options.pointer_tool.display().to_string();
            self.pointer =
                Some(self.launch(&tool, &["pointer", "move", "0", "0"], "pointer", true)?);
        }
        Ok(())
    }
    fn writer_close(&mut self) -> Result<()> {
        let ui = self.tool("ui_inspect", None)?;
        self.set_fact("uiBeforeClose", ui);
        self.key(&["--", " Unsaved close fixture"])?;
        wait("second edit acknowledged", || {
            let value = self.tool("get_text", None)?;
            Ok(serde_json::to_string(&value)?
                .contains("Unsaved close fixture")
                .then_some(()))
        })?;
        let saved_hash = sha(&self.source)?;
        self.kill_window()?;
        let dialog = wait("native close presents dirty-document decision", || {
            let value = self.tool("ui_inspect", None)?;
            Ok(value["dialog"]
                .as_object()
                .is_some_and(|dialog| !dialog.is_empty())
                .then_some(value))
        })?;
        self.set_fact("dirtyCloseDialog", dialog.clone());
        ensure(
            sha(&self.source)? == saved_hash,
            "Close prompt silently overwrote source",
        )?;
        self.screenshot("dirty-close.png")?;
        ensure(
            dialog["dialog"]["dialog"] == "saveChanges",
            "Writer dirty close dialog missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("full-US Escape cancels dirty close", || {
            Ok((self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
        })?;
        ensure(
            self.native()?.is_some() && sha(&self.source)? == saved_hash,
            "Writer Escape lost document",
        )?;
        self.checks
            .push("Physical full-US Escape cancels dirty close without changing source".into());
        self.kill_window()?;
        wait("second captured native close prompts", || {
            Ok((!self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
        })?;
        self.pointer_start()?;
        let x = match self.options.writer_close_outcome.as_str() {
            "cancel" => 861.0,
            "discard" => 787.0,
            _ => 719.0,
        };
        self.pointer_events(x, 511.0, &["p", "r"])?;
        if self.options.writer_close_outcome == "cancel" {
            wait("physical Cancel button cancels dirty close", || {
                Ok((self.tool("ui_inspect", None)?["dialog"].is_null()).then_some(()))
            })?;
            ensure(
                self.native()?.is_some()
                    && serde_json::to_string(&self.tool("get_text", None)?)?
                        .contains("Unsaved close fixture")
                    && sha(&self.source)? == saved_hash,
                "Writer Cancel lost unsaved document",
            )?;
            self.checks.push("Dirty native close presents Save/Discard/Cancel and physical Cancel preserves document and saved source".into());
        } else {
            wait("captured native close releases its document", || {
                if self.native()?.is_none() {
                    return Ok(Some(()));
                }
                let info = self.control_command("file.info")?;
                Ok((info["path"] != self.source.display().to_string()).then_some(()))
            })?;
            let persisted = self.inspect()?;
            let persisted_text = serde_json::to_string(&persisted)?;
            if self.options.writer_close_outcome == "discard" {
                ensure(
                    sha(&self.source)? == saved_hash
                        && !persisted_text.contains("Unsaved close fixture"),
                    "Writer discard changed saved file",
                )?;
            } else {
                ensure(
                    sha(&self.source)? != saved_hash
                        && persisted_text.contains("Unsaved close fixture"),
                    "Writer save omitted dirty edit",
                )?;
            }
            self.set_fact("closeOutcome",json!({"choice":self.options.writer_close_outcome,"savedSha256":sha(&self.source)?,"tree":self.tree()?}));
            self.set_fact("nativeCloseCompleted", json!(true));
            self.checks.push(format!("Physical {} close releases document with independently validated saved-file outcome",self.options.writer_close_outcome));
        }
        Ok(())
    }
    fn app_ui(&mut self) -> Result<Value> {
        if self.options.app == "writer" {
            self.tool("ui_inspect", None)
        } else if self.options.app == "slides" {
            self.tool("call_app", Some(json!({"method":"ui.inspect"})))
        } else {
            Ok(serde_json::from_str(&self.command(
                self.options.cli().to_str().ok_or("CLI path")?,
                &["send", &self.port.to_string(), "ui.inspect", "{}"],
            )?)?)
        }
    }
    fn dirty_close_probe(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        ensure(
            self.native()?
                .as_ref()
                .is_some_and(|n| n["id"] == self.window["id"]),
            "Native close target changed",
        )?;
        if self.options.app == "sheet" {
            self.pointer_events(156.0, 289.0, &["p", "r"])?;
            wait("captured dirty-close cell selected", || {
                Ok((self.control_command("document.inspect")?["activeCell"] == "C2").then_some(()))
            })?;
            self.key(&["--", marker])?;
            self.key(&["-k", "Return"])?;
            let value = wait("dirty close cell acknowledged", || {
                let value = self.tool("get_cell", Some(json!({"cell":"Summary!C2"})))?;
                Ok(serde_json::to_string(&value)?
                    .contains(marker)
                    .then_some(value))
            })?;
            self.set_fact("closeProbeDirtyCell", value);
        } else {
            self.pointer_events(520.0, 320.0, &["p", "r", "p", "r"])?;
            self.key(&["-k", "End"])?;
            self.key(&["--", marker])?;
            let value = wait("dirty close slide acknowledged", || {
                let value = self.tool("inspect_slide", Some(json!({"index":0})))?;
                Ok(serde_json::to_string(&value)?
                    .contains(marker)
                    .then_some(value))
            })?;
            self.set_fact("closeProbeDirtySlide", value);
        }
        let before = self.control_command("document.inspect")?;
        ensure(
            before["dirty"] == true && sha(&self.source)? == expected,
            "Dirty close probe changed source",
        )?;
        self.set_fact("closeProbeBefore", before);
        self.kill_window()?;
        thread::sleep(Duration::from_millis(300));
        let state = json!({"wrapperExit": self.processes.last_mut().and_then(|p|p.0.try_wait().ok().flatten()).map(|s|s.code()), "capturedNativePidPresent": Path::new(&format!("/proc/{}", self.pid)).exists(), "capturedWindowPresent": self.native()?.is_some()});
        self.set_fact("closeProbeProcessState", state);
        match self.control_command("document.inspect") {
            Ok(value) => self.set_fact("closeProbeAfter", value),
            Err(_) => {
                self.set_fact(
                    "closeProbeDocumentInspection",
                    json!("refused_after_close_request_cause_unconfirmed"),
                );
                let frame = self
                    .control
                    .as_ref()
                    .and_then(|c| c.frames.last())
                    .cloned()
                    .unwrap_or(Value::Null);
                self.set_fact("closeProbeRefusal", frame);
            }
        }
        let ui = self.app_ui()?;
        self.set_fact("closeProbeUi", ui);
        self.set_fact("closeProbeTree", self.tree()?);
        self.set_fact("exploratoryCloseProbe", json!(true));
        ensure(
            sha(&self.source)? == expected,
            "Close probe changed saved source",
        )?;
        self.screenshot("close-probe.png")?;
        Ok(())
    }
    fn sheet_close(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        let first = self.facts["closeProbeUi"]["dialog"].clone();
        ensure(
            first["name"] == "saveChanges" && first["values"]["uid"].as_i64().is_some(),
            "Spreadsheet close prompt missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape cancels spreadsheet native close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.sheet_retained(&expected, marker)?;
        self.checks.push("Physical Escape preserves complete unsaved spreadsheet content and saved source after native close".into());
        self.key(&["-M", "ctrl", "-k", "f", "-m", "ctrl"])?;
        wait("physical Find opens unrelated spreadsheet dialog", || {
            Ok((self.app_ui()?["dialog"]["name"] == "find").then_some(()))
        })?;
        self.kill_window()?;
        thread::sleep(Duration::from_millis(200));
        ensure(
            self.native()?.is_some() && self.app_ui()?["dialog"]["name"] == "find",
            "Find dialog did not cancel close",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape dismisses unrelated dialog", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.sheet_retained(&expected, marker)?;
        self.checks.push(
            "Native close during unrelated dialog is canceled without changing captured document"
                .into(),
        );
        self.kill_window()?;
        let dialog = wait("second captured spreadsheet native close prompts", || {
            let ui = self.app_ui()?;
            Ok(ui["dialog"].is_object().then_some(ui))
        })?;
        ensure(
            dialog["dialog"]["values"]["uid"] == first["values"]["uid"],
            "Spreadsheet close prompt changed owner",
        )?;
        let outcome = self.options.sheet_close_outcome.clone();
        if outcome == "error" {
            fs::set_permissions("/artifacts", fs::Permissions::from_mode(0o500))?;
        }
        let action = self.pointer_events(
            match outcome.as_str() {
                "cancel" => 642.0,
                "discard" => 574.0,
                _ => 693.0,
            },
            494.0,
            &["p", "r"],
        );
        let failed_message = if outcome == "error" && action.is_ok() {
            Some(wait(
                "failed physical spreadsheet Save reports error",
                || {
                    let ui = self.app_ui()?;
                    Ok((!ui["message"].is_null()).then_some(ui["message"].clone()))
                },
            ))
        } else {
            None
        };
        if outcome == "error" {
            fs::set_permissions("/artifacts", fs::Permissions::from_mode(0o700))?;
        }
        action?;
        if outcome == "cancel" || outcome == "error" {
            if outcome == "error" {
                let message = failed_message.ok_or("Failed save message absent")??;
                self.set_fact("failedCloseSaveMessage", message.clone());
                self.kill_window()?;
                thread::sleep(Duration::from_millis(200));
                ensure(
                    self.native()?.is_some() && self.app_ui()?["message"] == message,
                    "Failed save message lost",
                )?;
                self.key(&["-k", "Escape"])?;
                wait("physical Escape dismisses failed-save message", || {
                    Ok(self.app_ui()?["message"].is_null().then_some(()))
                })?;
            }
            wait("spreadsheet close confirmation retires", || {
                Ok(self.app_ui()?["dialog"].is_null().then_some(()))
            })?;
            self.sheet_retained(&expected, marker)?;
        } else {
            wait(
                "physical spreadsheet close releases captured document",
                || {
                    if self.native()?.is_none() {
                        return Ok(Some(()));
                    }
                    Ok((self.control_command("document.inspect")?["path"]
                        != self.source.display().to_string())
                    .then_some(()))
                },
            )?;
            let persisted = serde_json::to_string(&self.inspect()?)?;
            ensure(
                if outcome == "discard" {
                    sha(&self.source)? == expected && !persisted.contains(marker)
                } else {
                    sha(&self.source)? != expected && persisted.contains(marker)
                },
                "Spreadsheet close persisted wrong content",
            )?;
            self.set_fact("nativeCloseCompleted", json!(true));
        }
        self.set_fact(
            "spreadsheetCloseOutcome",
            json!({"choice":outcome,"savedSha256":sha(&self.source)?,"tree":self.tree()?}),
        );
        self.checks.push(format!("Physical spreadsheet {outcome} has independently validated saved-file and captured-document outcome"));
        Ok(())
    }
    fn sheet_retained(&mut self, expected: &str, marker: &str) -> Result<()> {
        let cell = self.tool("get_cell", Some(json!({"cell":"Summary!C2"})))?;
        ensure(
            self.native()?.is_some()
                && self.control_command("document.inspect")?["dirty"] == true
                && serde_json::to_string(&cell)?.contains(marker)
                && sha(&self.source)? == expected,
            "Spreadsheet dirty document not retained",
        )
    }
    fn slides_close(&mut self) -> Result<()> {
        let expected = sha(&self.source)?;
        let marker = "Unsaved provider close fixture";
        ensure(
            self.facts["closeProbeUi"]["dialog"] == "quit",
            "Presentation close prompt missing",
        )?;
        self.key(&["-k", "Escape"])?;
        wait("physical Escape cancels presentation dirty close", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        ensure(
            self.native()?.is_some()
                && serde_json::to_string(&self.tool("inspect_slide", Some(json!({"index":0})))?)?
                    .contains(marker)
                && sha(&self.source)? == expected,
            "Presentation Escape lost document",
        )?;
        self.checks.push("Physical Escape cancels presentation native close and preserves complete unsaved text and saved file".into());
        self.kill_window()?;
        wait("repeated native presentation close prompts again", || {
            Ok((self.app_ui()?["dialog"] == "quit").then_some(()))
        })?;
        let outcome = self.options.slides_close_outcome.clone();
        self.pointer_events(
            match outcome.as_str() {
                "cancel" => 777.0,
                "discard" => 592.0,
                _ => 854.0,
            },
            510.0,
            &["p", "r"],
        )?;
        if outcome == "cancel" {
            wait(
                "physical presentation Cancel preserves its document",
                || Ok(self.app_ui()?["dialog"].is_null().then_some(())),
            )?;
            ensure(
                self.native()?.is_some()
                    && self.control_command("document.inspect")?["dirty"] == true
                    && serde_json::to_string(
                        &self.tool("inspect_slide", Some(json!({"index":0})))?,
                    )?
                    .contains(marker)
                    && sha(&self.source)? == expected,
                "Presentation Cancel lost document",
            )?;
        } else {
            wait(
                "physical presentation close releases captured document",
                || {
                    if self.native()?.is_none() {
                        return Ok(Some(()));
                    }
                    Ok((self.control_command("document.inspect")?["path"]
                        != self.source.display().to_string())
                    .then_some(()))
                },
            )?;
            let persisted = serde_json::to_string(&self.inspect()?)?;
            ensure(
                if outcome == "discard" {
                    sha(&self.source)? == expected && !persisted.contains(marker)
                } else {
                    sha(&self.source)? != expected && persisted.contains(marker)
                },
                "Presentation close persisted wrong content",
            )?;
            self.set_fact("nativeCloseCompleted", json!(true));
        }
        self.set_fact(
            "presentationCloseOutcome",
            json!({"choice":outcome,"savedSha256":sha(&self.source)?,"tree":self.tree()?}),
        );
        self.checks.push(format!("Physical presentation {outcome} has independently validated saved-file and native-document outcome"));
        Ok(())
    }
    fn owned_choosers(&self) -> Result<Vec<Value>> {
        let backend = self.facts["privateChooser"]["backendPid"]
            .as_i64()
            .ok_or("Chooser backend PID missing")?;
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .filter(|node| {
                node["pid"] == backend
                    && ["con", "floating_con"].contains(&node["type"].as_str().unwrap_or(""))
                    && node["rect"]["width"].as_i64().is_some_and(|w| w > 0)
            })
            .cloned()
            .collect())
    }
    fn chooser(&self) -> Result<Value> {
        wait("exact owned standard chooser maps and gains focus", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|n| n["focused"] == true))
        })
    }
    fn chooser_absent(&self, id: &Value) -> Result<()> {
        wait("captured chooser retires", || {
            Ok((!self.owned_choosers()?.iter().any(|n| n["id"] == *id)).then_some(()))
        })
    }
    fn new_text(&mut self) -> Result<Value> {
        match self.options.app.as_str() {
            "writer" => self.tool("get_text", None),
            "sheet" => self.tool("get_cell", Some(json!({"cell":"Sheet1!A1"}))),
            _ => self.tool("inspect_slide", Some(json!({"index":0}))),
        }
    }
    fn new_retained(&mut self, expected: &str, marker: &str) -> Result<()> {
        let info = self.control_command(if self.options.app == "writer" {
            "file.info"
        } else {
            "document.inspect"
        })?;
        ensure(
            info["dirty"] == true
                && (info["path"].is_null() || info["path"] == "")
                && serde_json::to_string(&self.new_text()?)?.contains(marker)
                && sha(&self.source)? == expected,
            "New unsaved document was not retained",
        )
    }
    fn new_saveas(&mut self) -> Result<()> {
        ensure(
            self.chooser.is_some(),
            "New SaveAs needs private dialog tools",
        )?;
        let expected = sha(&self.source)?;
        let marker = "Unsaved new document fixture";
        let new_tool = match self.options.app.as_str() {
            "writer" => "new_document",
            "sheet" => "new_workbook",
            _ => "new_presentation",
        };
        self.tool(new_tool, None)?;
        match self.options.app.as_str() {
            "writer" => self.key(&["--", marker])?,
            "sheet" => {
                self.key(&["--", marker])?;
                self.key(&["-k", "Return"])?
            }
            _ => {
                let slide = self.tool("inspect_slide", Some(json!({"index":0})))?;
                let ui = self.app_ui()?;
                let info = self.control_command("document.inspect")?;
                let title = slide["shapes"]
                    .as_array()
                    .ok_or("Slide shapes missing")?
                    .iter()
                    .filter(|shape| {
                        ["title", "ctrTitle"].contains(&shape["placeholder"].as_str().unwrap_or(""))
                    })
                    .collect::<Vec<_>>();
                ensure(title.len() == 1, "New slide title placeholder missing")?;
                let b = title[0]["box"].as_array().ok_or("Title box missing")?;
                let r = ui["slideRect"].as_array().ok_or("Slide rect missing")?;
                let owner = self.native()?.ok_or("Native window missing")?;
                let scale = number(&r[2])? / number(&info["slideSize"][0])?;
                let x = number(&owner["rect"]["x"])?
                    + number(&r[0])?
                    + (number(&b[0])? + number(&b[2])? / 2.0) * scale;
                let y = number(&owner["rect"]["y"])?
                    + number(&r[1])?
                    + (number(&b[1])? + number(&b[3])? / 2.0) * scale;
                self.set_fact(
                    "newPresentationTitleTarget",
                    json!({"shape":title[0],"point":[x,y],"slideRect":r,"scale":scale}),
                );
                self.pointer_events(x, y, &["p", "r", "p", "r"])?;
                self.key(&["-k", "End"])?;
                self.key(&["--", marker])?;
            }
        }
        let content = wait("new document physical text acknowledged", || {
            let v = self.new_text()?;
            Ok(serde_json::to_string(&v)?.contains(marker).then_some(v))
        })?;
        self.set_fact("newUnsavedContent", content);
        self.new_retained(&expected, marker)?;
        if self.options.app == "sheet" {
            self.kill_window()?;
            wait("new unsaved workbook native close decision", || {
                Ok((self.app_ui()?["dialog"]["name"] == "saveChanges").then_some(()))
            })?;
            self.pointer_events(693.0, 494.0, &["p", "r"])?;
        } else {
            self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        }
        let first = self.chooser()?;
        self.set_fact("newSaveAsChooser", first.clone());
        self.screenshot("unsaved-chooser.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&first["id"])?;
        self.new_retained(&expected, marker)?;
        self.checks.push("New document actual standard SaveAs cancels physically while complete draft and original saved file remain intact".into());
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let second = self.chooser()?;
        let before = self
            .owned_choosers()?
            .into_iter()
            .map(|n| n["id"].clone())
            .collect::<Vec<_>>();
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&[
            "--",
            &format!(
                "/source/missing-fixture-save-folder/book.{}",
                self.options.extension()
            ),
        ])?;
        self.key(&["-k", "Return"])?;
        let invalid = wait("standard chooser reports invalid location", || {
            Ok(self
                .owned_choosers()?
                .into_iter()
                .find(|n| !before.contains(&n["id"])))
        })?;
        self.set_fact("newSaveAsInvalidLocation", invalid.clone());
        self.screenshot("unsaved-chooser-error.png")?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&invalid["id"])?;
        self.key(&["-k", "Escape"])?;
        self.chooser_absent(&second["id"])?;
        self.new_retained(&expected, marker)?;
        self.checks.push("New document invalid-location chooser error and physical cancellation preserve complete unsaved content".into());
        self.key(&["-M", "ctrl", "-k", "s", "-m", "ctrl"])?;
        let third = self.chooser()?;
        let saved = self.out(&format!("new-unsaved.{}", self.options.extension()));
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["--", saved.to_str().ok_or("SaveAs path")?])?;
        self.key(&["-k", "Return"])?;
        self.chooser_absent(&third["id"])?;
        wait(
            "explicit standard SaveAs writes generated native document",
            || Ok(saved.is_file().then_some(())),
        )?;
        let persisted = match self.options.app.as_str() {
            "writer" => formats::writer(&saved)?,
            "sheet" => formats::spreadsheet(&saved)?,
            _ => formats::presentation(&saved)?,
        };
        ensure(
            serde_json::to_string(&persisted)?.contains(marker) && sha(&self.source)? == expected,
            "SaveAs content or original source differs",
        )?;
        let info = wait("new SaveAs document acknowledged clean", || {
            let v = self.control_command(if self.options.app == "writer" {
                "file.info"
            } else {
                "document.inspect"
            })?;
            Ok((v["path"] == saved.display().to_string() && v["dirty"] == false).then_some(v))
        })?;
        self.set_fact(
            "newSaveAsResult",
            json!({"path":saved,"sha256":sha(&saved)?,"document":persisted,"live":info}),
        );
        self.screenshot("unsaved-saved.png")?;
        self.set_fact("completedPaint", json!("unsaved-saved.png"));
        self.kill_window()?;
        wait("explicit later clean native close succeeds", || {
            Ok(self.native()?.is_none().then_some(()))
        })?;
        self.set_fact("nativeCloseCompleted", json!(true));
        self.checks.push("Later explicit SaveAs persists complete new document, preserves original source and permits clean native close".into());
        Ok(())
    }
    fn picker_capture(&mut self) -> Result<Value> {
        let content = live::snapshot(self.control.as_mut().ok_or("Control unavailable")?, "writer")?;
        Ok(json!({"content":content,"info":self.control_command("file.info")?}))
    }
    fn copy_same(&mut self, expected:&Value, original:&str) -> Result<()> {
        ensure(self.picker_capture()?==*expected && sha(&self.source)?==original,"Copy export changed active content, saved path, dirty state or source")
    }
    fn copy_button(&self,name:&str) -> Result<Value> {
        wait(&format!("actual owned {name} control"),||self.a11y.as_ref().ok_or("AT-SPI unavailable")?.find(self.pid as u32,name,true))
    }
    fn copy_click(&mut self,name:&str,events:&[&str]) -> Result<(f64,f64)> {
        let row=self.copy_button(name)?;
        ensure(["button","push button","role:43"].contains(&row["role"].as_str().unwrap_or("")) && row["sensitive"]==true,"Captured export action is not a sensitive button")?;
        let bounds=self.a11y.as_ref().ok_or("AT-SPI unavailable")?.bounds_captured(&row)?;
        let origin_x=number(&self.window["rect"]["x"])?+number(&self.window["window_rect"]["x"])?;
        let origin_y=number(&self.window["rect"]["y"])?+number(&self.window["window_rect"]["y"])?;
        let point=(origin_x+bounds.0 as f64+bounds.2 as f64/2.,origin_y+bounds.1 as f64+bounds.3 as f64/2.);
        self.set_fact("copyExportCapturedControl",json!({"button":row,"bounds":bounds,"origin":[origin_x,origin_y]}));
        self.pointer_events(point.0,point.1,events)?;
        Ok(point)
    }
    fn copy_open_export(&mut self,format:&str) -> Result<()> {
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","ui.backstage",Some(json!({"value":true,"page":"export"})))?;
        self.copy_click(if format=="docx" {"Word document (*.docx)"} else {"OpenDocument Text (*.odt)"}, &["p","r"])?;
        Ok(())
    }
    fn copy_warning(&mut self) -> Result<Value> {
        let state=wait("conversion warning before destination chooser",||{
            let value=self.app_ui()?;
            Ok((!value["dialog"].is_null() || value["fileDialogOpen"]==true).then_some(value))
        })?;
        ensure(state["fileDialogOpen"]!=true && self.owned_choosers()?.is_empty(),"Lossy conversion opened destination without consent")?;
        ensure(state["dialog"]["dialog"]=="formatLoss" && state["dialog"]["loses_password"]==true,"Protected conversion warning missing")?;
        let notice=self.a11y.as_ref().ok_or("AT-SPI unavailable")?.find(self.pid as u32,"converted file will be unencrypted",false)?;
        ensure(notice.is_some(),"Unencrypted conversion warning is not accessible")?;
        Ok(state)
    }
    fn copy_export(&mut self) -> Result<()> {
        ensure(self.options.app=="writer" && self.chooser.is_some() && self.a11y.is_some(),"Private native copy export fixture required")?;
        self.pointer_start()?;
        let format=self.options.copy_export_format.clone();
        let original=sha(&self.source)?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","caret.docEnd",Some(json!({})))?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":"Unsaved copy export ownership marker"})))?;
        if format=="odt" {self.control.as_mut().ok_or("Control unavailable")?.command("writer","file.encrypt",Some(json!({"password":"Synthetic conversion protection"})))?;}
        let before=self.picker_capture()?;
        ensure(before["info"]["dirty"]==true && before["info"]["path"]==self.source.display().to_string(),"Copy source is not a dirty active document")?;
        self.copy_open_export(&format)?;
        if format=="docx" {
            let node=self.chooser()?;let target=self.out("explicit-document-copy.docx");self.picker_choose(&node,&target,false)?;
            wait("document copy publication",||Ok(target.is_file().then_some(())))?;
            self.copy_same(&before,&original)?;
            let parsed=formats::writer(&target)?;
            ensure(parsed["paragraphs"].as_array().is_some_and(|rows|rows.iter().any(|row|row["text"].as_str().is_some_and(|text|text.contains("Unsaved copy export ownership marker")))),"DOCX copy omitted unsaved content")?;
            let after=self.picker_capture()?;
            self.set_fact("copyExportOutcome",json!({"before":before,"after":after,"output":parsed,"outputSha256":sha(&target)?}));
            self.checks.push("Physical native document-copy export preserves complete active content, path and dirty state".into());
            self.copy_open_export("docx")?;
            let node=self.chooser()?;let mismatch=self.out("mismatched-copy.odt");self.picker_choose(&node,&mismatch,false)?;
            wait("explicit mismatched export refusal",||Ok(self.app_ui()?["status"].as_str().is_some_and(|text|text.contains("selected filename must end")).then_some(())))?;
            ensure(!mismatch.exists(),"Mismatched suffix published output")?;
            self.copy_same(&before,&original)?;
            self.checks.push("Mismatched DOCX suffix refuses publication and preserves working document".into());
            return Ok(());
        }
        self.copy_warning()?;
        self.screenshot("format-loss-before-consent.png")?;
        self.copy_click("Cancel",&["p","r"])?;
        wait("conversion Cancel",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
        self.copy_same(&before,&original)?;
        ensure(self.owned_choosers()?.is_empty(),"Conversion Cancel opened chooser")?;
        self.checks.push("Physical conversion Cancel creates no chooser and preserves unsaved document".into());
        self.copy_open_export("odt")?;self.copy_warning()?;
        let held=self.copy_click("Continue",&["p"])?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":" Revision while conversion is held"})))?;
        let expected=self.picker_capture()?;
        wait("changed owner retires conversion decision",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
        self.pointer_events(held.0,held.1,&["r"])?;
        self.copy_same(&expected,&original)?;
        ensure(self.owned_choosers()?.is_empty(),"Held stale Continue opened chooser")?;
        self.checks.push("Held Continue cannot dispatch after captured document revision changes".into());
        self.copy_open_export("odt")?;self.copy_warning()?;self.copy_click("Continue",&["p","r"])?;
        let node=self.chooser()?;let target=self.out("explicit-converted-copy.odt");self.picker_choose(&node,&target,false)?;
        wait("consented ODT copy",||Ok(target.is_file().then_some(())))?;
        self.copy_same(&expected,&original)?;
        ensure(formats::package_kind(&target)=="odt","Converted output is not ODT")?;
        let mut archive=zip::ZipArchive::new(File::open(&target)?)?;
        let mut xml=String::new();std::io::Read::read_to_string(&mut archive.by_name("content.xml")?,&mut xml)?;
        let text=roxmltree::Document::parse(&xml)?.descendants().filter_map(|node|node.text()).collect::<String>();
        ensure(text.contains("Unsaved copy export ownership marker") && text.contains("Revision while conversion is held"),"Converted ODT omitted unsaved content")?;
        self.set_fact("convertedCopy",json!({"sha256":sha(&target)?,"text":text}));
        self.checks.push("Consented ODT copy publishes parsed content while preserving dirty working document".into());
        self.key(&["-k","F12"])?;let node=self.chooser()?;let save_target=self.out("converted-save-as.odt");self.picker_choose(&node,&save_target,false)?;
        self.copy_warning()?;self.copy_click("Cancel",&["p","r"])?;
        wait("post-picker conversion Cancel",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
        self.copy_same(&expected,&original)?;
        ensure(!save_target.exists(),"Cancelled Save As published output")?;
        self.checks.push("Lossy Save As requires second captured decision and Cancel leaves no output".into());
        self.key(&["-k","F12"])?;let node=self.chooser()?;self.picker_choose(&node,&save_target,false)?;
        self.copy_warning()?;fs::write(&save_target,b"Newer independently created output")?;self.copy_click("Continue",&["p","r"])?;
        wait("changed destination warning retires",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
        self.copy_same(&expected,&original)?;
        ensure(fs::read(&save_target)?==b"Newer independently created output" && self.app_ui()?["status"].as_str().unwrap_or("").to_lowercase().contains("confirmed output"),"Newly created destination was overwritten")?;
        self.checks.push("Destination created during confirmation cannot be silently overwritten".into());
        fs::remove_file(&save_target)?;
        self.key(&["-k","F12"])?;let node=self.chooser()?;self.picker_choose(&node,&save_target,false)?;
        self.copy_warning()?;self.copy_click("Continue",&["p","r"])?;
        wait("confirmed Save As active path",||Ok((self.control_command("file.info")?["path"]==save_target.display().to_string()).then_some(())))?;
        ensure(sha(&self.source)?==original && save_target.is_file() && self.control_command("file.info")?["dirty"]==false && formats::package_kind(&save_target)=="odt","Valid converted Save As failed active-path policy")?;
        self.checks.push("Valid captured Save As publishes conversion and adopts clean saved path".into());
        Ok(())
    }
    fn picker_same(&mut self, expected: &Value, source_hash: &str) -> Result<()> {
        let actual = self.picker_capture()?;
        ensure(actual["content"] == expected["content"] && actual["info"]["path"] == expected["info"]["path"] && actual["info"]["dirty"] == expected["info"]["dirty"] && sha(&self.source)? == source_hash, "Late chooser changed the active document or saved source")
    }
    fn picker_reopen(&mut self) -> Result<()> {
        self.tool("open_document", Some(json!({"path":self.source})))?;
        wait("owned source reopens cleanly", || {
            let info = self.control_command("file.info")?;
            Ok((info["path"] == self.source.display().to_string() && info["dirty"] == false).then_some(()))
        })
    }
    fn picker_ask(&mut self, opening: bool) -> Result<Value> {
        wait("exact document owns focus before chooser", || {
            let native = self.native()?;
            Ok(native.filter(|row| row["id"] == self.window["id"] && row["focused"] == true))
        })?;
        if opening { self.key(&["-M","ctrl","-k","o","-m","ctrl"])?; }
        else { self.key(&["-k","F12"])?; }
        let node = self.chooser()?;
        let ui = self.app_ui()?;
        if let Some(open) = ui.get("fileDialogOpen") { ensure(open == true, "Provider did not acknowledge pending chooser")?; }
        self.set_fact("chooserOwnerLastPending",json!({"window":node,"ui":ui}));
        Ok(node)
    }
    fn picker_choose(&mut self, node: &Value, target: &Path, opening: bool) -> Result<Value> {
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;
        self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--",target.to_str().ok_or("Chooser target path")?])?;
        if opening { self.key(&["-k","Tab"])?; }
        self.key(&["-k","Return"])?;
        self.chooser_absent(&node["id"])?;
        wait("provider acknowledges chooser callback",||{
            let value = self.app_ui()?;
            Ok((value["fileDialogOpen"] == false).then_some(value))
        })
    }
    fn picker_ownership(&mut self) -> Result<()> {
        ensure(self.chooser.is_some() && self.options.app == "writer", "Private writer chooser required")?;
        let original_hash = sha(&self.source)?;
        let replaced = self.picker_ask(false)?;
        self.tool("new_document", None)?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":"Replacement content must never be saved by an old picker"})))?;
        let expected = self.picker_capture()?;
        let target = self.out("refused-replacement.docx");
        let ui = self.picker_choose(&replaced,&target,false)?;
        let after = self.picker_capture()?;
        self.set_fact("chooserReplacement",json!({"before":expected,"after":after,"outputExists":target.exists(),"ui":ui}));
        ensure(!target.exists() && ui["status"].as_str().unwrap_or("").to_lowercase().contains("document changed"),"Late SaveAs failed to refuse replacement")?;
        self.picker_same(&expected,&original_hash)?;
        self.checks.push("Late physical SaveAs refuses replacement before output and preserves unsaved content".into());
        self.picker_reopen()?;
        let edited = self.picker_ask(false)?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","ui.backstage",Some(json!({"value":true,"page":"export"})))?;
        ensure(self.app_ui()?["ui"]["backstage"] == true,"Backstage did not open while chooser pending")?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":"Revision while native chooser is open"})))?;
        let expected=self.picker_capture()?;let target=self.out("refused-revision.docx");
        let ui=self.picker_choose(&edited,&target,false)?;
        ensure(!target.exists() && ui["status"].as_str().unwrap_or("").to_lowercase().contains("document changed") && ui["ui"]["backstage"] == false,"Late SaveAs failed to reveal refusal outside Backstage")?;
        self.picker_same(&expected,&original_hash)?;
        self.screenshot("chooser-owner-refusal-visible.png")?;
        self.checks.push("Late physical SaveAs refuses newer edits and preserves dirty document".into());
        self.picker_reopen()?;
        let canceled=self.picker_ask(false)?;
        self.tool("new_document",None)?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":"Cancellation preserves this newer document"})))?;
        let expected=self.picker_capture()?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&canceled["id"])?;self.picker_same(&expected,&original_hash)?;
        self.checks.push("Canceling a stale native chooser preserves replacement content and path".into());
        self.picker_reopen()?;
        let opened=self.picker_ask(true)?;
        self.tool("new_document",None)?;
        self.control.as_mut().ok_or("Control unavailable")?.command("writer","text.insert",Some(json!({"text":"Open must not prompt to replace this bystander"})))?;
        let expected=self.picker_capture()?;let source=self.source.clone();let ui=self.picker_choose(&opened,&source,true)?;
        ensure(ui["dialog"].is_null() && ui["status"].as_str().unwrap_or("").to_lowercase().contains("document changed"),"Late Open touched bystander")?;
        self.picker_same(&expected,&original_hash)?;
        self.checks.push("Late physical Open refuses stale owner without a bystander Save Changes prompt".into());
        self.picker_reopen()?;
        let legitimate=self.picker_ask(false)?;let target=self.out("legitimate-copy.docx");
        self.picker_choose(&legitimate,&target,false)?;
        wait("same-owner SaveAs writes a copy",||Ok(target.is_file().then_some(())))?;
        ensure(formats::writer(&target)? == formats::writer(&self.source)? && sha(&self.source)? == original_hash,"Legitimate SaveAs changed content or original")?;
        let info=self.control_command("file.info")?;
        ensure(info["path"] == target.display().to_string() && info["dirty"] == false,"Legitimate SaveAs did not adopt copy cleanly")?;
        self.set_fact("chooserLegitimateCopy",json!({"path":target,"sha256":sha(&target)?,"document":formats::writer(&target)?}));
        self.checks.push("Legitimate same-owner SaveAs persists independently parsed complete content".into());
        let failed=self.picker_ask(false)?;let expected=self.picker_capture()?;
        let known=self.owned_choosers()?.into_iter().map(|row|row["id"].clone()).collect::<Vec<_>>();
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;
        self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--","/source/nonexistent-chooser-output-folder/refused.docx"])?;
        self.key(&["-k","Return"])?;
        let error=wait("native chooser presents unavailable destination error",||Ok(self.owned_choosers()?.into_iter().find(|row|!known.contains(&row["id"]))))?;
        self.screenshot("chooser-owner-destination-error.png")?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&error["id"])?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&failed["id"])?;
        self.picker_same(&expected,&original_hash)?;
        self.checks.push("Unavailable native SaveAs destination remains a chooser error and Cancel preserves content".into());
        let canceled=self.picker_ask(false)?;let expected=self.picker_capture()?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&canceled["id"])?;self.picker_same(&expected,&original_hash)?;
        self.checks.push("Ordinary SaveAs Cancel preserves the current content and path".into());
        self.screenshot("chooser-owner-final.png")?;
        Ok(())
    }
    fn print_pdf_files(&self) -> Result<Vec<PathBuf>> {
        Ok(fs::read_dir("/tmp")?.filter_map(|row|row.ok().map(|r|r.path())).filter(|path|path.file_name().is_some_and(|name|name.to_string_lossy().starts_with("wordcraft-print-") && name.to_string_lossy().ends_with(".pdf"))).collect())
    }
    fn viewer_choosers(&self,viewer_pid:i64,viewer_id:&Value)->Result<Vec<Value>> {
        let backend=self.facts["privateChooser"]["backendPid"].as_i64().ok_or("Private chooser PID missing")?;
        let tree=self.tree()?;let mut all=Vec::new();nodes(&tree,&mut all);
        Ok(all.into_iter().filter(|row|row["id"]!=*viewer_id && (row["pid"]==viewer_pid || row["pid"]==backend) && ["con","floating_con"].contains(&row["type"].as_str().unwrap_or(""))).cloned().collect())
    }
    fn document_probe(&mut self) -> Result<()> {
        ensure(self.options.app == "writer" && self.chooser.is_some(),"Writer private Print probe required")?;
        let original=sha(&self.source)?;
        let before_ui=self.app_ui()?;self.set_fact("printBefore",before_ui);
        self.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
        let print=wait("physical Print opens provider Print page",||{
            let ui=self.app_ui()?;
            Ok((ui["ui"]["backstage"]==true && ui["ui"]["backstagePage"]=="print").then_some(ui))
        })?;
        self.set_fact("printAfter",print);self.screenshot("print-page.png")?;
        ensure(sha(&self.source)?==original,"Print page mutated saved source")?;
        self.pointer_start()?;
        if self.options.pdf_viewer.is_some() {
            self.pointer_events(400.0,169.0,&["p","r"])?;
            let viewer=wait("configured PDF browser maps",||{
                let tree=self.tree()?;let mut all=Vec::new();nodes(&tree,&mut all);
                Ok(all.into_iter().find(|row|["brave-browser","brave"].contains(&row["app_id"].as_str().unwrap_or("")) && row["pid"].as_i64().is_some()).cloned())
            })?;
            let pdf=wait("print handoff retains a single temporary PDF",||{
                let files=self.print_pdf_files()?;Ok((files.len()==1).then(||files[0].clone()))
            })?;
            ensure(formats::package_kind(&pdf)=="pdf","Print handoff did not produce a PDF")?;
            let pid=viewer["pid"].as_i64().ok_or("Viewer PID missing")?;
            let cmdline=fs::read(format!("/proc/{pid}/cmdline"))?;
            save(&self.out("viewer-cmdline.json"),&json!({"pid":pid,"args":cmdline.split(|byte|*byte==0).filter(|part|!part.is_empty()).map(|part|String::from_utf8_lossy(part).to_string()).collect::<Vec<_>>(),"pdf":pdf}))?;
            let pdf_argument=pdf.to_string_lossy();
            ensure(cmdline.split(|byte|*byte==0).any(|part|part==pdf_argument.as_bytes() || part.strip_suffix(pdf_argument.as_bytes()).is_some_and(|prefix|prefix.last()==Some(&b' '))),"Browser process does not own the exact print PDF")?;
            self.screenshot("print-viewer.png")?;
            let (width,height,nonblack)=rasters::nonblack_pixels(&self.out("print-viewer.png"))?;
            ensure(nonblack>width*height/4,"PDF viewer paint is blank")?;
            self.set_fact("actualPdfViewer",json!({"native":viewer,"executable":fs::read_link(format!("/proc/{pid}/exe"))?,"path":pdf,"sha256":sha(&pdf)?,"paintedNonBlackPixels":nonblack}));
            self.checks.push("Configured retained browser maps with the exact temporary print PDF after delayed Rust handoff".into());
            self.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
            thread::sleep(Duration::from_millis(700));
            self.screenshot("viewer-print-preview.png")?;
            ensure(!rasters::compare_rasters(&[self.out("print-viewer.png")],&[self.out("viewer-print-preview.png")])?.is_empty(),"Browser Print preview did not visibly open")?;
            self.key(&["-k","Escape"])?;
            thread::sleep(Duration::from_millis(350));
            self.screenshot("viewer-print-after-escape.png")?;
            self.checks.push("Retained PDF viewer opens a physical Print preview and Escape cancels it".into());
            let open_viewer_save=|this:&mut Self|->Result<Value>{
                this.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
                thread::sleep(Duration::from_millis(500));
                this.pointer_events(1150.0,726.0,&["p","r"])?;
                wait("exact viewer Print Save chooser maps",||Ok(this.viewer_choosers(pid,&viewer["id"])?.into_iter().find(|row|row["focused"]==true)))
            };
            let absent=|this:&mut Self,id:&Value|->Result<()> {wait("captured viewer Save chooser retires",||Ok((!this.viewer_choosers(pid,&viewer["id"])?.iter().any(|row|row["id"]==*id)).then_some(())))};
            let first=open_viewer_save(self)?;
            self.key(&["-k","Escape"])?;absent(self,&first["id"])?;
            ensure(sha(&self.source)?==original && formats::package_kind(&pdf)=="pdf","Viewer Print Save cancellation changed source or temporary PDF")?;
            self.checks.push("Viewer Print Save chooser cancellation preserves source and print PDF".into());
            let second=open_viewer_save(self)?;
            let known=self.viewer_choosers(pid,&viewer["id"])?.into_iter().map(|row|row["id"].clone()).collect::<Vec<_>>();
            self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
            self.key(&["--","/source/nonexistent-viewer-print-folder/failed.pdf"])?;self.key(&["-k","Return"])?;
            let error=wait("viewer Print Save unavailable destination error",||Ok(self.viewer_choosers(pid,&viewer["id"])?.into_iter().find(|row|!known.contains(&row["id"]))))?;
            self.screenshot("viewer-print-unavailable.png")?;
            self.key(&["-k","Escape"])?;absent(self,&error["id"])?;
            self.key(&["-k","Escape"])?;absent(self,&second["id"])?;
            ensure(sha(&self.source)?==original,"Viewer Print Save unavailable destination changed source")?;
            self.checks.push("Viewer Print Save unavailable destination exposes owned error and cancels".into());
            let third=open_viewer_save(self)?;let printed=self.out("viewer-printed.pdf");
            self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
            self.key(&["--",printed.to_str().ok_or("Printed PDF path")?])?;self.key(&["-k","Return"])?;
            absent(self,&third["id"])?;wait("viewer Print Save PDF publication",||Ok(printed.is_file().then_some(())))?;
            ensure(formats::package_kind(&printed)=="pdf" && sha(&self.source)?==original,"Viewer Print Save failed or changed source")?;
            let pdf_tools=self.options.pdf_tools.as_ref().ok_or("PDF tools required")?;
            let text=self.command(pdf_tools.join("bin/pdftotext").to_str().ok_or("PDF text tool")?,&[printed.to_str().ok_or("Printed PDF")?,"-"])?;
            ensure(text.contains("Workflow heading") && text.contains("Second section."),"Viewer Print Save omitted document content")?;
            self.set_fact("nativePrintedPdf",json!({"path":printed,"sha256":sha(&printed)?,"text":text}));
            self.checks.push("Viewer Print Save produces independently parsed PDF content without source mutation".into());
            self.command("swaymsg",&[&format!("[con_id={}]",viewer["id"]),"kill"])?;
            wait("captured PDF viewer closes",||{
                let tree=self.tree()?;let mut all=Vec::new();nodes(&tree,&mut all);
                Ok((!all.into_iter().any(|row|row["id"]==viewer["id"])).then_some(()))
            })?;
        } else {
            self.pointer_events(400.0,169.0,&["p","r"])?;
            wait("unavailable PDF viewer exposes document status",||Ok((self.app_ui()?["ui"]["backstage"]==false).then_some(())))?;
            let log=fs::read_to_string(self.out("wordcraft.log"))?;
            ensure(log.to_lowercase().contains("print failed:") && self.print_pdf_files()?.is_empty() && sha(&self.source)?==original,"Failed PDF viewer handoff did not expose failure and clean temporary PDF")?;
            self.checks.push("Unavailable viewer failure exposes document status and removes temporary PDF".into());
        }
        self.key(&["-k","Escape"])?;
        wait("Escape dismisses provider Print page",||Ok((self.app_ui()?["ui"]["backstage"]==false).then_some(())))?;
        let after_ui=self.app_ui()?;self.set_fact("printAfterEscape",after_ui);
        ensure(sha(&self.source)?==original,"Print handoff changed source")?;
        self.checks.push("Physical Print invocation and Escape preserve the captured saved source".into());
        let pdf_tools=self.options.pdf_tools.as_ref().ok_or("PDF tools required")?.clone();
        let info=pdf_tools.join("bin/pdfinfo");let text=pdf_tools.join("bin/pdftotext");
        executable(&info)?;executable(&text)?;
        let mut baseline=Vec::new();
        for row in fs::read_dir(&self.options.output)? {let path=row?.path();if path.extension().is_some_and(|v|v=="pdf"){baseline.push((path.clone(),sha(&path)?));}}
        let open_pdf=|this:&mut Self|->Result<Value>{
            this.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
            wait("Print page before PDF export",||Ok((this.app_ui()?["ui"]["backstagePage"]=="print").then_some(())))?;
            this.pointer_events(400.0,272.0,&["p","r"])?;this.chooser()
        };
        let first=open_pdf(self)?;self.screenshot("print-pdf-cancel.png")?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&first["id"])?;
        ensure(sha(&self.source)?==original && baseline.iter().all(|(path,hash)|sha(path).ok().as_ref()==Some(hash)),"PDF chooser Cancel mutated source or existing output")?;
        self.checks.push("Physical PDF export chooser cancellation preserves source and output".into());
        let second=open_pdf(self)?;let known=self.owned_choosers()?.into_iter().map(|row|row["id"].clone()).collect::<Vec<_>>();
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--","/source/nonexistent-print-folder/failed.pdf"])?;self.key(&["-k","Return"])?;
        let error=wait("owned PDF chooser reports unavailable destination",||Ok(self.owned_choosers()?.into_iter().find(|row|!known.contains(&row["id"]))))?;
        self.screenshot("print-pdf-unavailable.png")?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&error["id"])?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&second["id"])?;
        ensure(sha(&self.source)?==original,"Unavailable PDF destination changed source")?;
        self.checks.push("Unavailable PDF destination remains an owned chooser error".into());
        let third=open_pdf(self)?;let target=self.out("print-copy.pdf");
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--",target.to_str().ok_or("PDF path")?])?;self.key(&["-k","Return"])?;self.chooser_absent(&third["id"])?;
        wait("explicit PDF copy publication",||Ok(target.is_file().then_some(())))?;
        ensure(formats::package_kind(&target)=="pdf" && sha(&self.source)?==original,"PDF export missing or source changed")?;
        let pdf_text=self.command(text.to_str().ok_or("PDF text tool")?,&[target.to_str().ok_or("PDF path")?,"-"])?;
        let metadata=self.command(info.to_str().ok_or("PDF info tool")?,&[target.to_str().ok_or("PDF path")?])?;
        ensure(pdf_text.contains("Workflow heading") && pdf_text.contains("Second section.") && metadata.contains("Pages:"),"Independent PDF content missing")?;
        self.set_fact("nativePdfCopy",json!({"path":target,"sha256":sha(&target)?,"text":pdf_text,"metadata":metadata}));
        self.checks.push("Print-page PDF chooser publishes independently parsed content without source mutation".into());
        self.key(&["-k","Escape"])?;
        Ok(())
    }
    fn provider_pdf_open(&mut self)->Result<Value> {
        self.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
        if self.options.app=="slides" {
            let ui=wait("presentation Print to PDF dialog",||{
                let ui=self.app_ui()?;Ok((!ui["dialog"].is_null()).then_some(ui))
            })?;
            self.set_fact("providerPrintOptions",ui);
            self.screenshot("provider-print-options.png")?;
            // The isolated compositor fixes the presentation window at 1440x1000.
            // The painted dialog's Save PDF button is centered at this point.
            self.pointer_events(854.0,528.0,&["p","r"])?;
        }
        self.chooser()
    }
    fn pdf_output(&mut self)->Result<()> {
        ensure(self.chooser.is_some() && ["sheet","slides"].contains(&self.options.app.as_str()),"Private provider PDF chooser required")?;
        self.pointer_start()?;
        let original=sha(&self.source)?;
        let first=self.provider_pdf_open()?;
        self.screenshot("provider-pdf-cancel.png")?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&first["id"])?;
        ensure(self.owned_choosers()?.is_empty() && sha(&self.source)?==original && !self.out("provider-print-copy.pdf").exists(),"PDF chooser Cancel mutated source or output")?;
        self.checks.push("Provider Print to PDF native chooser cancels without output or source mutation".into());
        let second=self.provider_pdf_open()?;
        let known=self.owned_choosers()?.into_iter().map(|row|row["id"].clone()).collect::<Vec<_>>();
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--","/source/nonexistent-provider-output-folder/failed.pdf"])?;self.key(&["-k","Return"])?;
        let error=wait("provider PDF destination error",||Ok(self.owned_choosers()?.into_iter().find(|row|!known.contains(&row["id"]))))?;
        self.screenshot("provider-pdf-error.png")?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&error["id"])?;
        self.key(&["-k","Escape"])?;self.chooser_absent(&second["id"])?;
        ensure(sha(&self.source)?==original,"Unavailable PDF destination mutated source")?;
        self.checks.push("Unavailable provider PDF destination remains an owned chooser error".into());
        let third=self.provider_pdf_open()?;let target=self.out("provider-print-copy.pdf");
        self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
        self.key(&["--",target.to_str().ok_or("PDF target")?])?;self.key(&["-k","Return"])?;self.chooser_absent(&third["id"])?;
        wait("provider PDF publication",||Ok(target.is_file().then_some(())))?;
        ensure(formats::package_kind(&target)=="pdf" && sha(&self.source)?==original,"Provider PDF output missing or source changed")?;
        let tools=self.options.pdf_tools.as_ref().ok_or("PDF tools required")?;
        let text=tools.join("bin/pdftotext");let info=tools.join("bin/pdfinfo");
        executable(&text)?;executable(&info)?;
        let contents=self.command(text.to_str().ok_or("PDF text tool")?,&[target.to_str().ok_or("PDF target")?,"-"])?;
        let metadata=self.command(info.to_str().ok_or("PDF info tool")?,&[target.to_str().ok_or("PDF target")?])?;
        let expected=if self.options.app=="sheet" {["60","#NAME?"]} else {["Synthetic title","Second slide"]};
        ensure(expected.iter().all(|marker|contents.contains(marker)) && metadata.contains("Pages:"),"Independent provider PDF content missing")?;
        self.set_fact("providerPrintedPdf",json!({"path":target,"sha256":sha(&target)?,"text":contents,"metadata":metadata}));
        self.checks.push("Provider Print to PDF Save publishes independently parsed content without source mutation".into());
        if self.options.app=="slides" {
            self.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
            wait("presentation Save PDF control before revision",||Ok((!self.app_ui()?["dialog"].is_null()).then_some(())))?;
            self.pointer_events(854.0,528.0,&["p"])?;
            self.control.as_mut().ok_or("Control unavailable")?.command("slides","slide.notes",Some(json!({"index":0,"text":"Revision while captured PDF control is held"})))?;
            wait("changed presentation retires Print dialog",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
            let before=live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?;
            self.pointer_events(854.0,528.0,&["r"])?;
            let after=live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?;
            ensure(before==after && self.owned_choosers()?.is_empty() && sha(&self.source)?==original,"Held Save PDF release after revision mutated document")?;
            self.checks.push("Presentation revision retires a held PDF action before release".into());
            self.key(&["-M","ctrl","-k","p","-m","ctrl"])?;
            wait("presentation Save PDF control before replacement",||Ok((!self.app_ui()?["dialog"].is_null()).then_some(())))?;
            self.pointer_events(854.0,528.0,&["p"])?;
            self.tool("new_presentation",None)?;
            wait("replacement presentation retires old Print dialog",||Ok(self.app_ui()?["dialog"].is_null().then_some(())))?;
            let before=live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?;
            self.pointer_events(854.0,528.0,&["r"])?;
            let after=live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?;
            ensure(before==after && self.owned_choosers()?.is_empty() && sha(&self.source)?==original && self.control_command("document.inspect")?["path"]!=self.source.display().to_string(),"Held Save PDF release after replacement touched bystander")?;
            self.checks.push("Replacing presentation retires held PDF action without opening a chooser".into());
            self.control.as_mut().ok_or("Control unavailable")?.command("slides","slide.hide",Some(json!({"index":0,"hidden":true})))?;
            let before=live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?;
            let picker=self.provider_pdf_open()?;let empty=self.out("no-printable-pages.pdf");
            self.key(&["-M","ctrl","-k","l","-m","ctrl"])?;self.key(&["-M","ctrl","-k","a","-m","ctrl"])?;
            self.key(&["--",empty.to_str().ok_or("Empty PDF path")?])?;self.key(&["-k","Return"])?;
            self.chooser_absent(&picker["id"])?;
            wait("PDF renderer reports no printable slides",||Ok(self.app_ui()?["status"].as_str().unwrap_or("").to_lowercase().contains("no slides").then_some(())))?;
            self.screenshot("provider-pdf-no-pages-error.png")?;
            ensure(!empty.exists() && sha(&self.source)?==original && live::snapshot(self.control.as_mut().ok_or("Control unavailable")?,"slides")?==before,"No-page PDF error published output or changed document")?;
            self.key(&["-k","Escape"])?;
            self.checks.push("No printable pages reports provider error before output publication".into());
        }
        Ok(())
    }
}

fn run(mut fixture: Native) -> Result<()> {
    let before = fixture.start()?;
    if fixture.options.history_probe {
        if fixture.options.app == "writer" { fixture.history()?; }
        else { fixture.provider_history()?; }
    } else { match fixture.options.app.as_str() {
        "writer" => fixture.writer_basic(&before)?,
        "sheet" => fixture.sheet_basic(&before)?,
        "slides" => fixture.slides_basic(&before)?,
        _ => unreachable!(),
    }; }
    if fixture.options.new_saveas {
        fixture.new_saveas()?;
    }
    if fixture.options.picker_ownership { fixture.picker_ownership()?; }
    if fixture.options.copy_export_probe { fixture.copy_export()?; }
    if fixture.options.document_probe { fixture.document_probe()?; }
    if fixture.options.pdf_output { fixture.pdf_output()?; }
    if (fixture.options.close_probe
        || !fixture.options.sheet_close_outcome.is_empty()
        || !fixture.options.slides_close_outcome.is_empty())
        && fixture.options.app != "writer"
    {
        fixture.dirty_close_probe()?;
    }
    if !fixture.options.sheet_close_outcome.is_empty() {
        fixture.sheet_close()?;
    }
    if !fixture.options.slides_close_outcome.is_empty() {
        fixture.slides_close()?;
    }
    if fixture.options.effects {
        let log = fs::read_to_string(fixture.out("sway.log"))?;
        let required = [
            "Creating scenefx FX renderer",
            "Using OpenGL ES",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ];
        ensure(
            required.iter().all(|marker| log.contains(marker)),
            "Software effects renderer proof missing",
        )?;
        fixture.set_fact("softwareEffectsProof", json!(required));
        fixture.checks.push("No-DRI software effects compositor initializes shaders, udmabuf and real rendered framebuffers".into());
    }
    fixture.screenshot("opened.png")?;
    let paint = if fixture.facts["nativeCloseCompleted"] == true {
        fixture.facts["completedPaint"]
            .as_str()
            .unwrap_or("reopened.png")
    } else {
        "opened.png"
    };
    let paint_path = fixture.out(paint);
    let (width, height, nonblack) = rasters::nonblack_pixels(&paint_path)?;
    ensure(
        nonblack > width * height / 4,
        "Native application paint is blank",
    )?;
    fixture.set_fact("paintEvidence", json!(paint));
    fixture.set_fact("paintedNonBlackPixels", json!(nonblack));
    save(&fixture.out("tree-opened.json"), &fixture.tree()?)?;
    save(
        &fixture.out("result.json"),
        &json!({"passed":true,"phase":if fixture.checks.len()>1{"native_partial"}else{"startup_only"},"app":fixture.options.app,"workflowComplete":false,"checks":fixture.checks,"facts":fixture.facts,"source":fixture.options.source_sha}),
    )?;
    Ok(())
}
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
mod immutable_input_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn caller_aliases_resolve_to_store_files_and_directories() -> Result<()> {
        let shell = env::split_paths(&env::var_os("PATH").ok_or("PATH required")?)
            .map(|directory| directory.join("sh"))
            .find(|path| path.is_file())
            .ok_or("Pinned shell required")?
            .canonicalize()?;
        let parent = shell.parent().ok_or("Pinned directory required")?;
        let folder = env::temp_dir().join(format!("office-input-alias-{}", std::process::id()));
        fs::create_dir(&folder)?;
        let result = (|| -> Result<()> {
            let binary = folder.join("binary");
            let chain = folder.join("chained-binary");
            let directory = folder.join("directory");
            symlink(&shell, &binary)?;
            symlink(&binary, &chain)?;
            symlink(parent, &directory)?;
            ensure(
                executable(&chain)? == shell,
                "Executable alias escaped unresolved",
            )?;
            ensure(
                immutable_input(&directory, true)? == parent,
                "Directory alias escaped unresolved",
            )?;
            ensure(
                immutable_input(&directory, false).is_err(),
                "Directory accepted as manifest",
            )?;
            ensure(
                immutable_input(&binary, true).is_err(),
                "File accepted as runtime directory",
            )?;
            let outside = folder.join("mutable-file");
            fs::write(&outside, "mutable")?;
            ensure(
                immutable_input(&outside, false).is_err(),
                "Mutable host input accepted",
            )?;
            ensure(
                immutable_input(&folder, true).is_err(),
                "Mutable host directory accepted",
            )?;
            symlink(folder.join("missing"), folder.join("dangling"))?;
            ensure(
                immutable_input(&folder.join("dangling"), false).is_err(),
                "Dangling alias accepted",
            )?;
            Ok(())
        })();
        fs::remove_dir_all(folder)?;
        result
    }
}
