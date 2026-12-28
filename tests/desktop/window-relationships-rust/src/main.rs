//! Private native parent/modal focus and actual keyboard-recipient regression.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn id(value: &Value) -> Result<i64> {
    value["id"]
        .as_i64()
        .ok_or_else(|| fail(format!("Native window ID missing: {value}")))
}
fn context_row(value: &Value, cid: i64) -> Result<&Value> {
    value
        .get(cid.to_string())
        .ok_or_else(|| fail(format!("Desktop context for {cid} missing")))
}

struct Options {
    sway: PathBuf,
    client: PathBuf,
    keyboard: PathBuf,
    state: PathBuf,
    output: PathBuf,
    private: Option<PathBuf>,
    effects: bool,
}
struct Children(Vec<Child>);
impl Children {
    fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let file = File::create(log)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(values)
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
    fn send(&mut self, index: usize, command: &str) -> Result<()> {
        let input = self.0[index]
            .stdin
            .as_mut()
            .ok_or("Client input unavailable")?;
        input.write_all(command.as_bytes())?;
        input.write_all(b"\n")?;
        input.flush()?;
        Ok(())
    }
}
impl Drop for Children {
    fn drop(&mut self) {
        for child in self.0.iter_mut().rev() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::killpg(child.id() as i32, libc::SIGTERM);
                }
            }
        }
        for child in self.0.iter_mut().rev() {
            let deadline = Instant::now() + Duration::from_secs(3);
            while child.try_wait().ok().flatten().is_none() {
                if Instant::now() >= deadline {
                    unsafe {
                        libc::killpg(child.id() as i32, libc::SIGKILL);
                    }
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
struct Fixture<'a> {
    options: &'a Options,
    values: BTreeMap<String, String>,
    swaymsg: PathBuf,
    children: Children,
    client: usize,
}
mod checks;
mod client;
mod process;
mod relationships;
mod session;
mod startup;
use checks::run;
use process::*;
use session::*;
type Environment = BTreeMap<String, String>;
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.private.is_some() {
            run(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Window relationships fixture failed: {error}");
        std::process::exit(1);
    }
}
