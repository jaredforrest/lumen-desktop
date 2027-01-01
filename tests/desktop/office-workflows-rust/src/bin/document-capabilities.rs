//! Installed CLI version ownership and print-to-file checks in a private boundary.
use lumen_office_workflows::{Result, ensure, error, formats};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

struct Options {
    writer: PathBuf,
    sheet: PathBuf,
    slides: PathBuf,
    pdf_tools: PathBuf,
    output: PathBuf,
    inside: bool,
}
#[path = "capabilities/boundary.rs"]
mod boundary;
#[path = "capabilities/output.rs"]
mod output;
#[path = "capabilities/print.rs"]
mod print;
#[path = "capabilities/versions.rs"]
mod versions;
use boundary::{options, outer};
fn actions(items: &[(&str, Value)]) -> Vec<String> {
    items
        .iter()
        .flat_map(|(name, value)| ["--cmd".to_owned(), format!("{name}={value}")])
        .collect()
}
struct Runner {
    o: Options,
    commands: Vec<Value>,
    checks: Vec<Value>,
}
impl Runner {
    fn call(&mut self, label: &str, tool: &Path, args: &[String]) -> Result<Output> {
        let mut child = Command::new(tool)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().ok_or("Provider stdout unavailable")?;
        let stderr = child.stderr.take().ok_or("Provider stderr unavailable")?;
        let capture = |mut pipe: Box<dyn Read + Send>| {
            thread::spawn(move || {
                let mut data = Vec::new();
                pipe.read_to_end(&mut data).map(|_| data)
            })
        };
        let out_task = capture(Box::new(stdout));
        let err_task = capture(Box::new(stderr));
        let status = match child.wait_timeout(Duration::from_secs(30))? {
            Some(status) => status,
            None => {
                child.kill()?;
                let _ = child.wait();
                return Err(error(format!("{label} timed out")));
            }
        };
        let result = Output {
            status,
            stdout: out_task
                .join()
                .map_err(|_| error("Provider stdout capture failed"))??,
            stderr: err_task
                .join()
                .map_err(|_| error("Provider stderr capture failed"))??,
        };
        fs::write(
            self.o.output.join(format!("{label}.stdout")),
            &result.stdout,
        )?;
        fs::write(
            self.o.output.join(format!("{label}.stderr")),
            &result.stderr,
        )?;
        self.commands.push(json!({"label":label,"argv":args,"returncode":result.status.code(),
                    "stdoutSha256":format!("{:x}",Sha256::digest(&result.stdout)),
                    "stderrSha256":format!("{:x}",Sha256::digest(&result.stderr))}));
        Ok(result)
    }
    fn check(&mut self, name: &str, passed: bool) -> Result<()> {
        self.checks.push(json!({"name":name,"passed":passed}));
        ensure(passed, name)
    }
    fn word_text(path: &Path) -> Result<String> {
        Ok(formats::writer(path)?["paragraphs"]
            .as_array()
            .ok_or("DOCX paragraphs missing")?
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"))
    }
    fn list(output: &Output, name: &str) -> Result<Vec<Value>> {
        let text = String::from_utf8(output.stdout.clone())?;
        text.lines()
            .filter_map(|line| line.strip_prefix(&format!("{name}: ")))
            .map(|json| Ok(serde_json::from_str(json)?))
            .collect()
    }
    fn writer_run(
        &mut self,
        label: &str,
        source: Option<&Path>,
        target: Option<&Path>,
        items: &[(&str, Value)],
    ) -> Result<Output> {
        let mut args = vec!["run".to_owned()];
        if let Some(source) = source {
            args.extend(["--file".to_owned(), source.display().to_string()]);
        }
        args.extend(actions(items));
        if let Some(target) = target {
            args.extend(["--save".to_owned(), target.display().to_string()]);
        }
        args.push("--print".to_owned());
        let tool = self.o.writer.clone();
        self.call(label, &tool, &args)
    }
    fn run(&mut self) -> Result<()> {
        let out = self.o.output.clone();
        for (name, tool) in [
            ("writer", self.o.writer.clone()),
            ("sheet", self.o.sheet.clone()),
            ("slides", self.o.slides.clone()),
        ] {
            let version = if name == "sheet" {
                "version"
            } else {
                "--version"
            };
            let got = self.call(&format!("{name}-version"), &tool, &[version.into()])?;
            self.check(&format!("{name} installed version"), got.status.success())?;
            let mut command_args = vec!["commands".to_owned()];
            if name != "slides" {
                command_args.push("--json".to_owned());
            }
            let got = self.call(&format!("{name}-commands"), &tool, &command_args)?;
            self.check(&format!("{name} installed commands"), got.status.success())?;
        }
        self.versions(&out)?;
        self.copies(&out)?;
        self.print_sheet(&out)
    }
}
fn inside(o: Options) -> Result<()> {
    ensure(
        // SAFETY: geteuid has no arguments or caller-side preconditions.
        std::process::id() == 1
            && unsafe { libc::geteuid() } != 0
            && env::var("HOME")? == "/home/fixture"
            && !Path::new("/dev/dri").exists(),
        "Private document boundary required",
    )?;
    let mut runner = Runner {
        o,
        commands: Vec::new(),
        checks: Vec::new(),
    };
    let result = runner.run();
    let report = json!({"passed":result.is_ok(),
            "scope":"CLI session versions and print-to-file only; no persistent history or printer submission",
            "checks":runner.checks,"commands":runner.commands,"installedTools":{
                "writer":formats::digest(&runner.o.writer)?,"sheet":formats::digest(&runner.o.sheet)?,
                "slides":formats::digest(&runner.o.slides)?},"error":result.as_ref().err().map(|e|e.to_string())});
    fs::write(
        runner.o.output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&report)?),
    )?;
    result
}
fn main() -> Result<()> {
    let o = options()?;
    if o.inside { inside(o) } else { outer(o) }
}
