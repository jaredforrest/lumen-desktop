//! Phone-facing verifier. No privileged actions or caller-selected programs.
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    net::SocketAddr,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    process::Command,
    sync::oneshot,
    time::timeout,
};
use webauthn_rs::prelude::*;
type Error = Box<dyn std::error::Error + Send + Sync>;
type App = Arc<Inbox>;
const MAX: usize = 16 * 1024 * 1024;
const WINDOW: Duration = Duration::from_secs(600);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    domain: String,
    listen: SocketAddr,
    phone: std::net::IpAddr,
    node: String,
    owner: u64,
    host: String,
    requester: String,
    accounts: BTreeMap<String, String>,
}
impl Policy {
    fn origin(&self) -> String {
        if self.listen.port() == 443 {
            format!("https://{}", self.domain)
        } else {
            format!("https://{}:{}", self.domain, self.listen.port())
        }
    }
    fn matches(&self, n: &Value) -> bool {
        n["StableID"] == self.node
            && n["User"] == self.owner
            && (n["Expired"].is_null() || n["Expired"] == false)
    }
    async fn verified(&self, ip: std::net::IpAddr) -> bool {
        if ip != self.phone {
            return false;
        }
        let mut cmd = Command::new("tailscale");
        cmd.args(["whois", "--json", &ip.to_string()])
            .kill_on_drop(true);
        matches!(timeout(Duration::from_secs(3),cmd.output()).await,Ok(Ok(out)) if out.status.success() && serde_json::from_slice::<Value>(&out.stdout).is_ok_and(|v| self.matches(&v["Node"])))
    }
}
struct Inbox {
    policy: Policy,
    web: Webauthn,
    data: Mutex<Data>,
}
#[derive(Default)]
struct Data {
    key: Option<Passkey>,
    registration: Option<(Instant, PasskeyRegistration)>,
    jobs: BTreeMap<String, Job>,
}
struct Job {
    account: String,
    description: Value,
    until: Instant,
    decision: Option<oneshot::Sender<bool>>,
    challenge: Option<(Instant, bool, PasskeyAuthentication)>,
    proof: Option<Vec<u8>>,
    phase: &'static str,
}
impl Job {
    fn pending(&self) -> bool {
        self.decision.as_ref().is_some_and(|d| !d.is_closed()) && Instant::now() < self.until
    }
    fn consume(&mut self, yes: bool) -> Result<(), StatusCode> {
        if !self.pending() {
            return Err(StatusCode::GONE);
        }
        self.decision
            .take()
            .unwrap()
            .send(yes)
            .map_err(|_| StatusCode::GONE)?;
        self.phase = if yes { "Approved" } else { "Denied" };
        Ok(())
    }
}
mod adapter;
mod decision;
mod http;
use adapter::start_adapter;
use decision::decide;
use http::{list, review_server};
fn configuration(p: Policy) -> Result<(Policy, Webauthn, Option<Passkey>), Error> {
    let web = WebauthnBuilder::new(&p.domain, &Url::parse(&p.origin())?)?
        .rp_name("Lumen approval")
        .build()?;
    let key = if Path::new("credential.json").try_exists()? {
        Some(serde_json::from_slice(&fs::read("credential.json")?)?)
    } else {
        None
    };

    Ok((p, web, key))
}
fn listen(p: &Policy) -> Result<socket2::Socket, Error> {
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    sock.bind_device(Some(b"tailscale0"))?;
    sock.set_reuse_address(true)?;
    sock.set_nonblocking(true)?;
    sock.bind(&p.listen.into())?;
    sock.listen(16)?;

    Ok(sock)
}
async fn tls_config() -> Result<axum_server::tls_rustls::RustlsConfig, Error> {
    let creds = std::path::PathBuf::from(
        std::env::var_os("CREDENTIALS_DIRECTORY").ok_or("TLS credentials")?,
    );
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| "TLS provider")?;
    let tls =
        axum_server::tls_rustls::RustlsConfig::from_pem_file(creds.join("cert"), creds.join("key"))
            .await?;

    Ok(tls)
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Error> {
    let p: Policy =
        serde_json::from_slice(&fs::read(std::env::args_os().nth(1).ok_or("policy")?)?)?;
    if std::env::args().nth(2).as_deref() == Some("review") {
        return review_server(p).await;
    }
    let (p, web, key) = configuration(p)?;
    let app = Arc::new(Inbox {
        policy: p,
        web,
        data: Mutex::new(Data {
            key,
            ..Default::default()
        }),
    });
    start_adapter(&app)?;
    let api = "/run/phone-inbox/api";
    if Path::new(api).exists() {
        fs::remove_file(api)?;
    }
    let listener = UnixListener::bind(api)?;
    fs::set_permissions(api, fs::Permissions::from_mode(0o666))?;
    let identity = Command::new("id")
        .args(["-u", "lumen-review"])
        .output()
        .await?;
    let uid: u32 = std::str::from_utf8(&identity.stdout)?.trim().parse()?;
    if !identity.status.success() || uid == 0 {
        return Err("review user missing".into());
    }
    let slots = Arc::new(tokio::sync::Semaphore::new(8));
    loop {
        let (mut stream, _) = listener.accept().await?;
        if stream.peer_cred()?.uid() != uid {
            continue;
        }
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let state = app.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let _ = timeout(Duration::from_secs(8), async {
                let len = stream.read_u32().await? as usize;
                if len > 32768 {
                    return Err::<(), Error>("too large".into());
                }
                let mut bytes = vec![0; len];
                stream.read_exact(&mut bytes).await?;
                let result = if len == 0 {
                    Ok(list(State(state)).await)
                } else {
                    decide(State(state), Json(serde_json::from_slice(&bytes)?)).await
                };
                let (code, value) = match result {
                    Ok(Json(v)) => (200, v),
                    Err(status) => (status.as_u16(), Value::Null),
                };
                let body = serde_json::to_vec(&value)?;
                stream.write_u16(code).await?;
                stream.write_u32(body.len() as u32).await?;
                stream.write_all(&body).await?;
                Ok(())
            })
            .await;
        });
    }
}

#[cfg(test)]
mod tests;
