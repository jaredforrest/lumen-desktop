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
        let tail = |ip: std::net::IpAddr| matches!(ip,std::net::IpAddr::V4(a) if a.octets()[0]==100 &&
                (64..128).contains(&a.octets()[1]));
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
        matches!(timeout(Duration::from_secs(3),cmd.output()).await, Ok(Ok(out)) if out.status.success() &&
                self.matches(&out.stdout))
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
mod startup;
mod web;
use startup::random;
use web::{show, submit};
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
    let listener = startup::listener(&policy)?;
    let code = startup::issue_code(&policy).await?;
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
mod tests;
