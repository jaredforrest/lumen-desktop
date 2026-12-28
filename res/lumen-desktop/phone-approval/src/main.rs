//! One immutable action per invocation. All policy comes from the host, never HTTP.
use axum::{
    Form, Router,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::{
    fs,
    io::Read,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    process::Command,
    time::{sleep, timeout},
};

const WINDOW: Duration = Duration::from_secs(600);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    listen: SocketAddr,
    phone: Ipv4Addr,
    node: String,
    owner: u64,
    requester: String,
    unit: String,
    title: String,
    detail: String,
}
impl Policy {
    fn valid(&self) -> bool {
        let tail = |ip: std::net::IpAddr| matches!(ip,std::net::IpAddr::V4(a) if a.octets()[0]==100 && (64..128).contains(&a.octets()[1]));
        tail(self.listen.ip())
            && tail(self.phone.into())
            && self.listen.port() >= 1024
            && !self.node.is_empty()
            && self.owner != 0
            && !self.requester.is_empty()
            && self
                .requester
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && self.unit.strip_suffix(".service").is_some_and(|s| {
                s.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            })
    }
    fn matches(&self, data: &[u8]) -> bool {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(data) else {
            return false;
        };
        let n = &v["Node"];
        n["StableID"] == self.node
            && n["User"] == self.owner
            && (n["Expired"].is_null() || n["Expired"] == false)
    }
    async fn verify(&self, addr: SocketAddr) -> bool {
        if addr.ip() != self.phone {
            return false;
        }
        let mut cmd = Command::new("tailscale");
        cmd.kill_on_drop(true)
            .args(["whois", "--json", &self.phone.to_string()]);
        matches!(timeout(Duration::from_secs(3),cmd.output()).await, Ok(Ok(out)) if out.status.success() && self.matches(&out.stdout))
    }
}
#[derive(PartialEq, Debug, Clone, Copy)]
enum Phase {
    Pending,
    Denied,
    Expired,
    Locked,
    Running,
    Completed,
    Failed,
}
struct Gate {
    deadline: Instant,
    token: String,
    code: String,
    attempts: u8,
    phase: Phase,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    token: String,
    choice: String,
    #[serde(default)]
    code: String,
}
impl Gate {
    fn decide(&mut self, d: &Decision, now: Instant) -> bool {
        if self.phase != Phase::Pending || self.token != d.token {
            return false;
        }
        if now >= self.deadline {
            self.phase = Phase::Expired;
            return false;
        }
        match d.choice.as_str() {
            "deny" => self.phase = Phase::Denied,
            "allow" if d.code == self.code => self.phase = Phase::Running,
            "allow" => {
                self.attempts += 1;
                if self.attempts >= 3 {
                    self.phase = Phase::Locked
                }
                return false;
            }
            _ => return false,
        }
        true
    }
}
struct Broker {
    policy: Policy,
    gate: Mutex<Gate>,
}
type Shared = Arc<Broker>;
fn escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn sheet(content: String) -> Response {
    let mut r = Html(format!(
        "{}{content}</main></html>",
        include_str!("sheet.html")
    ))
    .into_response();
    for (k, v) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
        ),
    ] {
        r.headers_mut().insert(k, v.parse().unwrap());
    }
    r
}
fn page(b: &Broker) -> Response {
    let g = b.gate.lock().unwrap();
    let p = &b.policy;
    match g.phase {
        Phase::Pending if Instant::now() < g.deadline => {
            let seconds = g
                .deadline
                .saturating_duration_since(Instant::now())
                .as_secs();
            let hint = if g.attempts == 0 {
                "Enter the code from your request."
            } else {
                "Incorrect code. Check the request."
            };
            sheet(format!(
                r#"<h1>{}</h1><p>{}</p>
            <form method="post" style="display:block;border:0">
            <input type="hidden" name="token" value="{}">
            <input aria-label="Approval code" placeholder="6-digit code" name="code" type="text" inputmode="numeric" autocomplete="off" required pattern="[0-9]{{6}}" maxlength="6">
            <time>{hint}<br>Expires in {} min.</time>
            <div style="display:grid;grid-template-columns:1fr 1fr;border-top:1px solid var(--line)">
            <button name="choice" value="deny" formnovalidate>Don’t Allow</button>
            <button name="choice" value="allow">Allow Once</button></div></form>"#,
                escaped(&p.title),
                escaped(&p.detail),
                g.token,
                seconds.div_ceil(60)
            ))
        }
        Phase::Running => {
            let mut r = sheet("<h1>Approved</h1><p>Waiting for the result…</p>".into());
            r.headers_mut()
                .insert("refresh", "3; url=/".parse().unwrap());
            r
        }
        phase => {
            let label = match phase {
                Phase::Completed => "Completed",
                Phase::Failed => "Action failed",
                Phase::Denied => "Denied",
                Phase::Locked => "Too many attempts",
                _ => "Expired",
            };
            sheet(format!("<h1>{label}</h1><p>{}</p>", escaped(&p.title)))
        }
    }
}
fn headers_ok(h: &HeaderMap, listen: SocketAddr, post: bool) -> bool {
    let only = |k: &str, v: &str| {
        let mut it = h.get_all(k).iter();
        it.next().is_some_and(|x| x == v) && it.next().is_none()
    };
    only("host", &listen.to_string()) && (!post || only("origin", &format!("http://{listen}")))
}
async fn show(
    State(b): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
) -> Response {
    if !headers_ok(&h, b.policy.listen, false) || !b.policy.verify(addr).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    page(&b)
}
async fn submit(
    State(b): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Form(d): Form<Decision>,
) -> Response {
    if !headers_ok(&h, b.policy.listen, true) || !b.policy.verify(addr).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    let accepted = b.gate.lock().unwrap().decide(&d, Instant::now());
    if !accepted && b.gate.lock().unwrap().token != d.token {
        return StatusCode::FORBIDDEN.into_response();
    }
    page(&b)
}
fn random() -> std::io::Result<[u8; 32]> {
    let mut bytes = [0; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}
async fn supervise(b: Shared) {
    loop {
        sleep(Duration::from_millis(150)).await;
        let phase = {
            let mut g = b.gate.lock().unwrap();
            if g.phase == Phase::Pending && Instant::now() >= g.deadline {
                g.phase = Phase::Expired
            }
            g.phase
        };
        if phase == Phase::Pending {
            continue;
        }
        eprintln!("{} {phase:?}", b.policy.unit);
        if phase == Phase::Running {
            let result = Command::new("systemctl")
                .args(["--no-ask-password", "start", &b.policy.unit])
                .status()
                .await;
            let outcome = if result.is_ok_and(|s| s.success()) {
                Phase::Completed
            } else {
                Phase::Failed
            };
            b.gate.lock().unwrap().phase = outcome;
            eprintln!("{} {outcome:?}", b.policy.unit);
        }
        sleep(Duration::from_secs(30)).await;
        return;
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let policy: Policy = serde_json::from_slice(&fs::read(
        std::env::args_os().nth(1).ok_or("Missing policy")?,
    )?)?;
    if !policy.valid() {
        return Err("Invalid approval policy".into());
    }
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    sock.bind_device(Some(b"tailscale0"))?;
    sock.set_reuse_address(true)?;
    sock.bind(&policy.listen.into())?;
    sock.listen(8)?;
    sock.set_nonblocking(true)?;
    let listener = TcpListener::from_std(sock.into())?;
    let code = format!(
        "{:06}",
        u64::from_le_bytes(random()?[..8].try_into()?) % 1_000_000
    );
    let file = Path::new(&std::env::var("RUNTIME_DIRECTORY")?).join("code");
    fs::write(&file, &code)?;
    if !Command::new("setfacl")
        .args(["-m", &format!("u:{}:r", policy.requester)])
        .arg(&file)
        .status()
        .await?
        .success()
    {
        return Err("Cannot grant code access".into());
    }
    let gate = Mutex::new(Gate {
        deadline: Instant::now() + WINDOW,
        token: random()?.iter().map(|x| format!("{x:02x}")).collect(),
        code,
        attempts: 0,
        phase: Phase::Pending,
    });
    eprintln!("Pending {} http://{}/", policy.unit, policy.listen);
    let b = Arc::new(Broker { policy, gate });
    let app = Router::new()
        .route("/", get(show).post(submit))
        .layer(DefaultBodyLimit::max(512))
        .with_state(b.clone());
    tokio::select! {
        result=axum::serve(listener,app.into_make_service_with_connect_info::<SocketAddr>()).into_future()=>result?,
        _=supervise(b.clone())=>{}
    }
    if b.gate.lock().unwrap().phase == Phase::Failed {
        return Err("Action failed".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gate() -> Gate {
        Gate {
            deadline: Instant::now() + WINDOW,
            token: "fixture".into(),
            code: "012345".into(),
            phase: Phase::Pending,
            attempts: 0,
        }
    }
    fn allow() -> Decision {
        Decision {
            token: "fixture".into(),
            code: "012345".into(),
            choice: "allow".into(),
        }
    }
    fn policy() -> Policy {
        Policy {
            listen: "100.100.10.1:8000".parse().unwrap(),
            phone: "100.100.10.2".parse().unwrap(),
            node: "node".into(),
            owner: 1,
            requester: "fixture".into(),
            unit: "example.service".into(),
            title: "Example".into(),
            detail: "Test".into(),
        }
    }
    #[test]
    fn immutable_unit_and_address() {
        let mut p = policy();
        assert!(p.valid());
        for bad in [
            "--help.service",
            "../evil.service",
            "evil.timer",
            "foo bar.service",
        ] {
            p.unit = bad.into();
            assert!(!p.valid())
        }
        let mut p = policy();
        p.listen = "0.0.0.0:8080".parse().unwrap();
        assert!(!p.valid());
    }
    #[test]
    fn identity() {
        let p = policy();
        for (node, user, expired, valid) in [
            ("node", 1, false, true),
            ("other", 1, false, false),
            ("node", 2, false, false),
            ("node", 1, true, false),
        ] {
            assert_eq!(
                p.matches(
                    &serde_json::to_vec(
                        &serde_json::json!({"Node":{"StableID":node,"User":user,"Expired":expired}})
                    )
                    .unwrap()
                ),
                valid
            );
        }
        assert!(!p.matches(b"invalid"));
    }
    #[test]
    fn host_origin() {
        let mut h = HeaderMap::new();
        let a = policy().listen;
        h.insert("host", a.to_string().parse().unwrap());
        assert!(headers_ok(&h, a, false));
        assert!(!headers_ok(&h, a, true));
        h.insert("origin", format!("http://{a}").parse().unwrap());
        assert!(headers_ok(&h, a, true));
        h.append("origin", "http://other".parse().unwrap());
        assert!(!headers_ok(&h, a, true));
    }
    #[test]
    fn expiry_and_token() {
        let mut g = gate();
        let mut d = allow();
        d.token.clear();
        assert!(!g.decide(&d, Instant::now()));
        assert_eq!(g.phase, Phase::Pending);
        assert!(!g.decide(&allow(), g.deadline));
        assert_eq!(g.phase, Phase::Expired);
    }
    #[test]
    fn lockout() {
        let mut g = gate();
        let mut d = allow();
        d.code = "12345".into();
        for _ in 0..3 {
            assert!(!g.decide(&d, Instant::now()))
        }
        assert_eq!(g.phase, Phase::Locked);
        assert!(!g.decide(&allow(), Instant::now()));
    }
    #[test]
    fn deny() {
        let mut g = gate();
        let mut d = allow();
        d.choice = "deny".into();
        d.code.clear();
        assert!(g.decide(&d, Instant::now()));
        assert_eq!(g.phase, Phase::Denied);
        assert!(!g.decide(&allow(), Instant::now()));
    }
    #[test]
    fn one_winner() {
        let g = Arc::new(Mutex::new(gate()));
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let g = g.clone();
                std::thread::spawn(move || g.lock().unwrap().decide(&allow(), Instant::now()))
            })
            .collect();
        assert_eq!(
            workers
                .into_iter()
                .filter_map(|w| w.join().unwrap().then_some(()))
                .count(),
            1
        );
        assert_eq!(g.lock().unwrap().phase, Phase::Running);
    }
    #[test]
    fn escaped_text() {
        assert_eq!(escaped("<script>&"), "&lt;script&gt;&amp;")
    }
}
