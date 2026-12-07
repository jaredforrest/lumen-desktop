use std::{env, ffi::OsString, os::unix::ffi::OsStringExt, process::{self, Command, Stdio}};

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--probe") {
        println!("pid={}", process::id());
        println!("args={:?}", &args[1..]);
        println!("path={:?}", env::var_os("PATH"));
        println!("value={:?}", env::var_os("LAUNCHER_TEST_VALUE"));
        process::exit(env::var("LAUNCHER_TEST_EXIT").unwrap().parse().unwrap());
    }
    let wrapper = &args[0];
    let prefix = args[1].to_str().unwrap();
    let forwarded = vec![OsString::new(), OsString::from("two words"), OsString::from("'\";$(literal)"), OsString::from_vec(vec![0xff, b'x'])];
    for inherited in [Some("/inherited bin:/other"), Some(""), None] {
        let mut command = Command::new(wrapper);
        command.arg("--probe").args(&forwarded)
            .env("LAUNCHER_TEST_VALUE", "preserved")
            .env("LAUNCHER_TEST_EXIT", "23")
            .stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(path) = inherited { command.env("PATH", path); } else { command.env_remove("PATH"); }
        let child = command.spawn().unwrap();
        let pid = child.id();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(23), "{:?}", output);
        let expected_path = match inherited { Some(p) if !p.is_empty() => format!("{prefix}:{p}"), _ => prefix.to_string() };
        let expected = format!("pid={pid}\nargs={forwarded:?}\npath={:?}\nvalue={:?}\n", Some(OsString::from(expected_path)), Some(OsString::from("preserved")));
        assert_eq!(output.stdout, expected.as_bytes());
        assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    }
    println!("Native launcher preserved PID, arguments, environment, PATH precedence and exit status");
}
