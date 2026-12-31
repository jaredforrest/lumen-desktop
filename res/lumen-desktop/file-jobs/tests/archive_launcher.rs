//! Real desktop-entry helper and daemon, isolated from the user's session.
use serde_json::{Value,json};
use std::fs::{self,OpenOptions};
use std::io::{BufRead,BufReader,Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child,Command};
use std::time::{Duration,Instant};
struct Fixture {root:PathBuf,daemon:Child}
impl Drop for Fixture {fn drop(&mut self){let _=self.daemon.kill();let _=self.daemon.wait();
        let _=fs::remove_dir_all(&self.root);}}
fn main(){
    if std::env::var_os("LUMEN_ARCHIVE_LAUNCHER_STUB").is_some(){
        let mut log=OpenOptions::new().create(true).append(true).open(
            std::env::var_os("LUMEN_ARCHIVE_LAUNCHER_LOG").unwrap()).unwrap();
        writeln!(log,"{}",std::env::args().nth(1).unwrap()).unwrap();return;
    }
    let root=std::env::temp_dir().join(format!("lumen-archive-launch-{}",
            fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap().trim()));
    fs::create_dir(&root).unwrap();
    let daemon=Command::new(env!("CARGO_BIN_EXE_lumen-file-jobs")).arg("serve").env("HOME",&root).env("XDG_STATE_HOME",
        root.join("state")).env("XDG_RUNTIME_DIR",&root).spawn().unwrap();
    let f=Fixture {root,daemon};
    let deadline=Instant::now()+Duration::from_secs(10);
    while !f.root.join("lumen-file-operations.sock").exists(){assert!(Instant::now()<deadline);
        std::thread::sleep(Duration::from_millis(10));}
    let archive=f.root.join("space name.zip");fs::write(&archive,include_bytes!("fixtures/valid.zip")).unwrap();
    let uri=format!("file://{}",archive.to_str().unwrap().replace(' ',"%20"));
    let output=Command::new(env!("CARGO_BIN_EXE_lumen-extract-archive")).args(["--files-launcher",
            std::env::current_exe().unwrap().to_str().unwrap(),&uri])
        .env("HOME",&f.root).env("XDG_RUNTIME_DIR",&f.root).env("DBUS_SESSION_BUS_ADDRESS","unix:path=/nonexistent")
        .env("LUMEN_ARCHIVE_LAUNCHER_STUB","1").env("LUMEN_ARCHIVE_LAUNCHER_LOG",
            f.root.join("calls")).output().unwrap();
    assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
    loop {
        let mut socket=UnixStream::connect(f.root.join("lumen-file-operations.sock")).unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        writeln!(socket,"{}",json!({"action":"job-status"})).unwrap();
        let mut text=String::new();BufReader::new(socket).read_line(&mut text).unwrap();
        let status:Value=serde_json::from_str(&text).unwrap();let job=&status["jobs"][0];
        if job["state"]=="complete" {assert_eq!(job["operation"],"extract");assert!(job["bytes"].as_u64().unwrap()>0);
            assert_eq!(PathBuf::from(job["selected"].as_str().unwrap()),f.root.join("space name"));break;}
        assert_eq!(job["state"],"running","{job}");assert!(Instant::now()<deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(f.root.join("calls")).unwrap().lines().collect::<Vec<_>>(),
        vec![f.root.to_str().unwrap(),f.root.join("space name").to_str().unwrap()]);
    assert!(f.root.join("space name/Documents/hello.txt").is_file());
    assert!(archive.is_file());
    println!("Archive launcher, file URI handoff, daemon progress and extracted result passed.");
}
