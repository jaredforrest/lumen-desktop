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
        format!("https://{}:{}", self.domain, self.listen.port())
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
use http::{gate, list};
fn configuration() -> Result<(Policy, Webauthn, Option<Passkey>), Error> {
    let p: Policy =
        serde_json::from_slice(&fs::read(std::env::args_os().nth(1).ok_or("policy")?)?)?;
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
    let (p, web, key) = configuration()?;
    let sock = listen(&p)?;
    let tls = tls_config().await?;
    let app = Arc::new(Inbox {
        policy: p,
        web,
        data: Mutex::new(Data {
            key,
            ..Default::default()
        }),
    });
    start_adapter(&app)?;
    let router = Router::new()
        .route(
            "/",
            get(
                |axum::Extension(nonce): axum::Extension<String>| async move {
                    Html(include_str!("index.html").replace("__NONCE__", &nonce))
                },
            ),
        )
        .route("/requests", get(list))
        .route("/decision", post(decide))
        .layer(DefaultBodyLimit::max(32768))
        .layer(middleware::from_fn_with_state(app.clone(), gate))
        .with_state(app);
    axum_server::from_tcp_rustls(sock.into(), tls)?
        .serve(router.into_make_service_with_connect_info::<SocketAddr>())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
