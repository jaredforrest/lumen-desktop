//! Run in a fresh user/network namespace only. No live daemon or system bus.
use std::{
    env, fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::Duration,
};
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn run(args: &[&str]) -> String {
    let output = Command::new(args[0]).args(&args[1..]).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}
fn mock_command(args: &[String]) -> bool {
    match Path::new(&args[0]).file_name().unwrap().to_str().unwrap() {
        "tailscale" => {
            assert_eq!(args[1..], ["whois", "--json", "100.99.1.2"]);
            println!("{}", r#"{"Node":{"StableID":"fixture","User":1}}"#);
            return true;
        }
        "systemctl" => {
            use std::io::Write;
            writeln!(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open("called")
                    .unwrap(),
                "{}",
                args[1..].join(" ")
            )
            .unwrap();
            std::process::exit(i32::from(Path::new("fail").exists()))
        }
        _ => false,
    }
}

fn start_server(bin: &Path, tmp: &str) -> Server {
    let server = Server(
        Command::new(&bin)
            .arg("policy")
            .env_clear()
            .env("PATH", &tmp)
            .env("HOME", &tmp)
            .env("RUNTIME_DIRECTORY", &tmp)
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );
    for _ in 0..100 {
        if Path::new("code").exists() {
            break;
        }
        sleep(Duration::from_millis(20))
    }
    server
}

fn exercise(bin: &Path, tmp: &str, expected: &str) {
    let origin = "http://100.99.1.1:8794";
    let request = |ip: &str, extra: &[&str]| {
        let mut args = vec![
            "curl",
            "-q",
            "--noproxy",
            "*",
            "--max-time",
            "4",
            "-sS",
            "--interface",
            ip,
            origin,
        ];
        args.extend(extra);
        run(&args)
    };
    let phone = "100.99.1.2";
    if expected == "Action failed" {
        fs::write("fail", "").unwrap()
    }
    let _server = start_server(bin, tmp);
    let code = fs::read_to_string("code").unwrap();
    assert_eq!(request("100.99.1.1", &["-w", "%{http_code}"]), "403");
    let html = request(phone, &[]);
    let token = html
        .split("name=\"token\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let choice = if expected == "Denied" {
        "deny"
    } else {
        "allow"
    };
    let body = format!("token={token}&code={code}&choice={choice}");
    assert_eq!(request(phone, &["-d", &body, "-w", "%{http_code}"]), "403");
    let origin_header = format!("Origin: {origin}");
    for _ in 0..2 {
        request(phone, &["-H", &origin_header, "-d", &body]);
    }
    for _ in 0..30 {
        if request(phone, &[]).contains(expected) {
            break;
        }
        sleep(Duration::from_millis(100))
    }
    assert!(request(phone, &[]).contains(expected));
    verify_action(expected);
}

fn verify_action(expected: &str) {
    if expected == "Denied" {
        assert!(!Path::new("called").exists())
    } else {
        assert_eq!(
            fs::read_to_string("called").unwrap().trim(),
            "--no-ask-password start fixture.service"
        );
        fs::remove_file("called").unwrap();
    }
    fs::remove_file("code").unwrap();
}

fn main() {
    let args: Vec<_> = env::args().collect();
    if mock_command(&args) {
        return;
    }
    let net = fs::read_link("/proc/self/ns/net").unwrap();
    if let Some(parent) = env::args_os().nth(2) {
        assert_ne!(net, Path::new(&parent));
    } else {
        assert!(
            Command::new("unshare")
                .arg("-Urn")
                .arg(env::current_exe().unwrap())
                .arg(env::args_os().nth(1).unwrap())
                .arg(net)
                .status()
                .unwrap()
                .success()
        );
        return;
    }
    run(&["ip", "link", "set", "lo", "name", "tailscale0"]);
    for ip in ["100.99.1.1/32", "100.99.1.2/32"] {
        run(&["ip", "addr", "add", ip, "dev", "tailscale0"]);
    }
    run(&["ip", "link", "set", "tailscale0", "up"]);
    let bin = fs::canonicalize(env::args().nth(1).unwrap()).unwrap();
    let tmp = run(&["mktemp", "-d"]);
    env::set_current_dir(&tmp).unwrap();
    for name in ["tailscale", "systemctl"] {
        std::os::unix::fs::symlink(env::current_exe().unwrap(), name).unwrap();
    }
    std::os::unix::fs::symlink(run(&["which", "setfacl"]), "setfacl").unwrap();
    let policy = concat!(
        r#"{"listen":"100.99.1.1:8794","phone":"100.99.1.2","node":"fixture","#,
        r#""owner":1,"requester":"root","unit":"fixture.service","#,
        r#""title":"Check","detail":"No host action"}"#,
    );
    fs::write("policy", policy).unwrap();
    for expected in ["Denied", "Completed", "Action failed"] {
        exercise(&bin, &tmp, expected);
    }
    env::set_current_dir("/").unwrap();
    fs::remove_dir_all(tmp).unwrap();
}
