//! Actual Wayland preedit/commit and physical key ownership in the owned launcher.
use lumen_search_native_fixture::{Result, Session, copy_tree, ensure, s, sha_file, wait};
use serde_json::{Value, json};
use std::{env, fs, io::Write, path::PathBuf};
#[path = "composition/report.rs"]
mod report;
use report::report;
fn state(f: &Session, pid: u32) -> Result<Value> {
    let value: Value = serde_json::from_str(&f.call(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &pid.to_string(),
            "call",
            "composition",
            "status",
        ],
    )?)?;
    fs::write(
        f.out.join("last-state.json"),
        serde_json::to_vec_pretty(&value)?,
    )?;
    Ok(value)
}
fn reset(f: &Session, pid: u32) -> Result<()> {
    f.call(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &pid.to_string(),
            "call",
            "composition",
            "reset",
        ],
    )?;
    wait("focused empty actual editor", 10, || {
        let v = state(f, pid)?;
        Ok((v["focus"] == true && v["query"] == "" && v["selected"] == 0).then_some(()))
    })
}
fn send(f: &mut Session, child: usize, log: &str, serial: &mut u32, command: &str) -> Result<()> {
    *serial += 1;
    f.write(child, &format!("{serial} {command}\n"))?;
    wait("input protocol roundtrip acknowledgement", 5, || {
        Ok(fs::read_to_string(f.out.join(log))?
            .lines()
            .any(|line| line.starts_with(&format!("ack {serial}")))
            .then_some(()))
    })
}
fn key(f: &mut Session, keyboard: usize, serial: &mut u32, code: u32) -> Result<()> {
    for pressed in [1, 0] {
        send_keyboard(f, keyboard, serial, &format!("k {code} {pressed}"))?;
    }
    Ok(())
}
fn send_keyboard(f: &mut Session, child: usize, serial: &mut u32, command: &str) -> Result<()> {
    *serial += 1;
    let (op, rest) = command.split_once(' ').ok_or("keyboard command")?;
    let mut transcript = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(f.out.join("keyboard-commands.jsonl"))?;
    writeln!(
        transcript,
        "{}",
        json!({"serial":serial,"operation":op,"arguments":rest})
    )?;
    f.write(child, &format!("{op} {serial} {rest}\n"))?;
    wait("physical keyboard roundtrip", 5, || {
        Ok(fs::read_to_string(f.out.join("keyboard.log"))?
            .lines()
            .any(|line| line == format!("ack {serial}"))
            .then_some(()))
    })
}

#[path = "composition/form.rs"]
mod form;
#[path = "composition/layout.rs"]
mod layout;
#[path = "composition/preedit.rs"]
mod preedit;
#[path = "composition/setup.rs"]
mod setup;
struct Input<'a> {
    f: &'a mut Session,
    pid: u32,
    ime: usize,
    keyboard_index: usize,
    serial: u32,
    keyboard_serial: u32,
    global: PathBuf,
    checks: Vec<Value>,
}
impl Input<'_> {
    fn send(&mut self, op: &str) -> Result<()> {
        send(self.f, self.ime, "input-method.log", &mut self.serial, op)
    }
    fn key(&mut self, code: u32) -> Result<()> {
        key(self.f, self.keyboard_index, &mut self.keyboard_serial, code)
    }
    fn command(&mut self, op: &str) -> Result<()> {
        send_keyboard(self.f, self.keyboard_index, &mut self.keyboard_serial, op)
    }
    fn check(mut self) -> Result<Vec<Value>> {
        self.begin()?;
        self.ungrabbed()?;
        self.unicode()?;
        self.arrows()?;
        self.commit()?;
        self.ordinary()?;
        self.tooltip()?;
        self.escape()?;
        self.dead_key()?;
        self.altgr()?;
        self.shortcut()?;
        self.open_form()?;
        let form_after = self.enter()?;
        self.cancel(form_after)?;
        self.submit()?;
        Ok(self.checks)
    }
}
fn run() -> Result<()> {
    let setup::Options {
        launcher,
        sway,
        keyboard,
        output,
        driver,
        font,
        effects,
    } = setup::options()?;
    let mut f = Session::new(&output, &launcher, &sway, "lumen-ime-")?;
    setup::configure(&mut f, driver, font, effects)?;
    let assets = setup::assets(&f)?;
    let global = setup::compositor(&mut f, &sway)?;
    let (keyboard_index, ime) = setup::input(&mut f, &keyboard)?;
    let (pid, shell_executable) = setup::shell(&mut f)?;
    let checks = Input {
        f: &mut f,
        pid,
        ime,
        keyboard_index,
        serial: 0,
        keyboard_serial: 0,
        global,
        checks: vec![],
    }
    .check()?;
    report(
        f,
        checks,
        Inputs {
            launcher,
            shell_executable,
            sway,
            keyboard,
            assets,
        },
    )
}
fn main() {
    if let Err(error) = run() {
        eprintln!("composition: {error}");
        std::process::exit(1);
    }
}

struct Inputs {
    launcher: PathBuf,
    shell_executable: PathBuf,
    sway: PathBuf,
    keyboard: PathBuf,
    assets: PathBuf,
}
