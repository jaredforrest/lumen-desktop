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
#[path="office-native-workflows/display.rs"]
mod display;
#[path="office-native-workflows/startup.rs"]
mod startup;
#[path="office-native-workflows/reopen.rs"]
mod reopen;
#[path="office-native-workflows/scenarios.rs"]
mod scenarios;
use scenarios::run;
#[path="office-native-workflows/writer_close.rs"]
mod writer_close;
#[path="office-native-workflows/dirty_close.rs"]
mod dirty_close;
#[path="office-native-workflows/sheet_close.rs"]
mod sheet_close;
#[path="office-native-workflows/slides_close.rs"]
mod slides_close;
#[path="office-native-workflows/choosers.rs"]
mod choosers;
#[path="office-native-workflows/new_document.rs"]
mod new_document;
#[path="office-native-workflows/copy_export.rs"]
mod copy_export;
#[path="office-native-workflows/conversion.rs"]
mod conversion;
#[path="office-native-workflows/ownership.rs"]
mod ownership;
impl Native {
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
#[path="office-native-workflows/immutable_input_tests.rs"]
mod immutable_input_tests;
