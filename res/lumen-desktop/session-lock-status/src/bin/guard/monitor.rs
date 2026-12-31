use super::{
    Instant, Owner, Reply, SECOND, SHELL, UnixDatagram, Value, env, io, lock_state, run, sleep,
    version,
};
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Fault {
    Display,
    Exhausted,
    Shell(u32),
}
#[derive(Default)]
struct History {
    issue: Option<(Fault, Instant, u32)>,
    healthy: Option<Instant>,
}
impl History {
    fn observe(&mut self, issue: Option<Fault>, now: Instant) -> Option<Fault> {
        let Some(issue) = issue else {
            // One healthy sample interrupts the consecutive misses. Keep the
            // outage clock until the UI has remained healthy for five seconds.
            if let Some((_, _, count)) = self.issue.as_mut() {
                *count = 0;
            }
            if now.duration_since(*self.healthy.get_or_insert(now)) >= 5 * SECOND {
                self.issue = None
            }
            return None;
        };
        self.healthy = None;
        let (last, start, count) = self.issue.get_or_insert((issue, now, 0));
        if *last != issue {
            (*last, *start, *count) = (issue, now, 0)
        }
        *count += 1;
        let delay = if matches!(issue, Fault::Shell(_)) {
            6
        } else {
            30
        };
        (*count >= 3 && now.duration_since(*start) >= delay * SECOND).then_some(issue)
    }
}

fn shell_status() -> Option<String> {
    match run(
        "systemctl",
        &["--user", "show", "-p", "ActiveState,MainPID,Result", SHELL],
    ) {
        Reply::Ok(s) => Some(s),
        _ => None,
    }
}
fn field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.lines().find_map(|l| l.strip_prefix(key))
}
fn classify() -> Result<Option<Fault>, ()> {
    let state = version();
    if state == Reply::Timeout && run("wayland-info", &[]) == Reply::Timeout {
        return Ok(Some(Fault::Display));
    }
    if lock_state(&state).ok_or(())? {
        // A locked session may intentionally stop rendering the desktop.
        return Err(());
    }
    let status = shell_status().ok_or(())?;
    match field(&status, "ActiveState=") {
        Some("failed") if field(&status, "Result=") == Some("start-limit-hit") => {
            Ok(Some(Fault::Exhausted))
        }
        Some("active") => {
            let pid = field(&status, "MainPID=").ok_or(())?;
            let id = pid.parse::<u32>().ok().filter(|v| *v > 1).ok_or(())?;
            match run(
                "quickshell",
                &["ipc", "--pid", pid, "call", "desktop", "status"],
            ) {
                Reply::Timeout => Ok(Some(Fault::Shell(id))),
                Reply::Ok(s)
                    if serde_json::from_str::<Value>(&s).is_ok_and(|v| v["screens"].is_array()) =>
                {
                    Ok(None)
                }
                _ => Err(()),
            }
        }
        _ => Err(()),
    }
}

pub(super) fn monitor(terminate: bool) -> io::Result<()> {
    let owner = Owner::connect()?;
    let notify = UnixDatagram::unbound()?;
    notify.connect(env::var_os("NOTIFY_SOCKET").ok_or(io::ErrorKind::NotFound)?)?;
    let mut history = History::default();
    let mut last = Instant::now();
    while owner.current() {
        notify.send(b"WATCHDOG=1")?;
        let result = classify();
        let now = Instant::now();
        if now.duration_since(last) > 10 * SECOND || result.is_err() {
            history = History::default()
        }
        last = now;
        if let Ok(observation) = result {
            if let Some(fault) = history.observe(observation, now) {
                if !owner.current() {
                    break;
                }

                if recover(&owner, fault, terminate) {
                    return Ok(());
                }
                history = History::default();
            }
        }
        sleep(2 * SECOND)
    }
    Ok(())
}

fn recover(owner: &Owner, fault: Fault, terminate: bool) -> bool {
    match fault {
        Fault::Shell(pid) => {
            if shell_status().is_some_and(|s| {
                field(&s, "MainPID=") == Some(pid.to_string().as_str())
                    && field(&s, "ActiveState=") == Some("active")
            }) && owner.current()
            {
                eprintln!("Restarting unresponsive Lumen shell");
                run("systemctl", &["--user", "--no-block", "try-restart", SHELL]);
            }
        }
        _ if terminate && classify() == Ok(Some(fault)) && owner.current() => {
            eprintln!("Ending graphical login after sustained {fault:?} failure");
            if owner.signal(libc::SIGTERM) {
                sleep(4 * SECOND);
                if owner.current() {
                    owner.signal(libc::SIGKILL);
                }
            }
            return true;
        }
        _ => eprintln!("Sustained {fault:?} failure, automatic logout disabled"),
    }
    false
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
