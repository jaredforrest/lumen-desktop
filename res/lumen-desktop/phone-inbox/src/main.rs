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
fn enrollment() -> bool {
    fs::symlink_metadata("/run/phone-inbox-enroll").is_ok_and(|m| {
        m.is_file()
            && m.uid() == 0
            && m.mode() & 0o022 == 0
            && m.modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age < WINDOW)
    })
}
async fn gate(
    State(app): State<App>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let origin = app.policy.origin();
    let headers = req.headers();
    if headers.get("host").and_then(|v| v.to_str().ok()) != Some(&origin[8..])
        || (req.method() == "POST"
            && headers.get("origin").and_then(|v| v.to_str().ok()) != Some(&origin))
        || !app.policy.verified(addr.ip()).await
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let nonce = Uuid::new_v4().simple().to_string();
    let mut req = req;
    req.extensions_mut().insert(nonce.clone());
    let mut res = next.run(req).await;
    for (k, v) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; script-src 'nonce-__NONCE__'; connect-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        res.headers_mut()
            .insert(k, v.replace("__NONCE__", &nonce).parse().unwrap());
    }
    res
}
async fn list(State(app): State<App>) -> Json<Value> {
    let d = app.data.lock().unwrap();
    let jobs:Vec<_>=d.jobs.iter().map(|(id,j)|json!({"id":id,"title":app.policy.accounts[&j.account],"status":j.phase,"pending":j.pending(),"seconds":j.until.saturating_duration_since(Instant::now()).as_secs()})).collect();
    Json(
        json!({"host":app.policy.host,"user":app.policy.requester,"paired":d.key.is_some(),"enroll":enrollment(),"jobs":jobs}),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: String,
    action: String,
    credential: Option<Value>,
}
async fn decide(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<Json<Value>, StatusCode> {
    let mut d = app.data.lock().unwrap();
    let bad = StatusCode::FORBIDDEN;
    if input.action == "enroll" && input.id.is_empty() && d.key.is_none() && enrollment() {
        if let Some(response) = input.credential {
            let (until, state) = d.registration.take().ok_or(bad)?;
            if Instant::now() >= until {
                return Err(bad);
            }
            let key = app
                .web
                .finish_passkey_registration(
                    &serde_json::from_value(response).map_err(|_| bad)?,
                    &state,
                )
                .map_err(|_| bad)?;
            use std::io::Write;
            let mut f = fs::File::create_new("credential.json").map_err(|_| bad)?;
            f.write_all(&serde_json::to_vec(&key).map_err(|_| bad)?)
                .and_then(|_| f.sync_all())
                .map_err(|_| bad)?;
            d.key = Some(key);
            return Ok(Json(json!({"ok":true})));
        }
        let (opts, state) = app
            .web
            .start_passkey_registration(
                Uuid::new_v4(),
                &app.policy.requester,
                &app.policy.host,
                None,
            )
            .map_err(|_| bad)?;
        d.registration = Some((Instant::now() + Duration::from_secs(90), state));
        return Ok(Json(json!(opts)));
    }
    let key = d.key.clone().ok_or(bad)?;
    let job = d.jobs.get_mut(&input.id).ok_or(StatusCode::GONE)?;
    if input.action == "review" {
        return Ok(Json(job.description.clone()));
    }
    if !job.pending() {
        return Err(StatusCode::GONE);
    }
    let yes = match input.action.as_str() {
        "approve" => true,
        "deny" => false,
        _ => return Err(bad),
    };
    if let Some(response) = input.credential {
        let (until, choice, state) = job.challenge.take().ok_or(bad)?;
        if choice != yes || Instant::now() >= until {
            return Err(bad);
        }
        let result = app
            .web
            .finish_passkey_authentication(
                &serde_json::from_value(response).map_err(|_| bad)?,
                &state,
            )
            .map_err(|_| bad)?;
        if !result.user_verified() || result.cred_id() != key.cred_id() {
            return Err(bad);
        }
        job.consume(yes)?;
        return Ok(Json(json!({"ok":true})));
    }
    let (opts, state) = app
        .web
        .start_passkey_authentication(&[key])
        .map_err(|_| bad)?;
    job.challenge = Some((Instant::now() + Duration::from_secs(90), yes, state));
    Ok(Json(json!(opts)))
}
async fn local(mut client: UnixStream, app: App) -> Result<(), Error> {
    let uid = client.peer_cred()?.uid();
    let identity = Command::new("id")
        .args(["-nu", &uid.to_string()])
        .output()
        .await?;
    let account = std::str::from_utf8(&identity.stdout)?.trim().to_owned();
    if !identity.status.success() || !app.policy.accounts.contains_key(&account) {
        return Err("unregistered adapter".into());
    }
    let message = timeout(Duration::from_secs(10), async {
        let size = client.read_u32().await? as usize;
        if size > MAX {
            return Err("oversize".into());
        }
        let mut body = vec![0; size];
        client.read_exact(&mut body).await?;
        Ok::<_, Error>(body)
    })
    .await??;
    let description: Value = serde_json::from_slice(&message)?;
    if !description["detail"].is_string() {
        return Err("missing summary".into());
    }
    let id = format!("{}-{:x}", Uuid::new_v4(), Sha256::digest(&message));
    let (tx, rx) = oneshot::channel();
    {
        let mut d = app.data.lock().unwrap();
        d.jobs.retain(|_, j| {
            j.decision.is_some()
                || j.phase == "Running"
                || j.phase == "Approved"
                || Instant::now() < j.until
        });
        if d.key.is_none()
            || d.jobs.len() >= 12
            || d.jobs.values().any(|j| {
                j.account == account
                    && (j.pending() || j.phase == "Running" || j.phase == "Approved")
            })
        {
            return Err("unavailable".into());
        }
        d.jobs.insert(
            id.clone(),
            Job {
                account,
                description,
                until: Instant::now() + WINDOW,
                decision: Some(tx),
                challenge: None,
                phase: "Pending",
            },
        );
    }
    let _ = client.write_all(b"PENDING\n").await;
    let phase = tokio::select! {
        _=client.read_u8()=>"Cancelled",
        _=tokio::time::sleep(WINDOW)=>"Expired",
        choice=rx=>if choice==Ok(true) {
            app.data.lock().unwrap().jobs.get_mut(&id).unwrap().phase="Running";
            if client.write_all(b"APPROVED\n").await.is_err(){"Interrupted"}
            else{match timeout(Duration::from_secs(2800),client.read_u8()).await{Ok(Ok(1))=>"Completed",Ok(Ok(0))=>"Failed",_=>"Interrupted"}}
        }else{let _=client.write_all(b"DENIED\n").await;"Denied"}
    };
    let mut d = app.data.lock().unwrap();
    if let Some(job) = d.jobs.get_mut(&id) {
        job.decision = None;
        job.challenge = None;
        job.phase = phase;
        job.until = Instant::now() + Duration::from_secs(120);
        job.description = Value::Null;
    }
    eprintln!("Request {id} {phase}");
    Ok(())
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Error> {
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
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    sock.bind_device(Some(b"tailscale0"))?;
    sock.set_reuse_address(true)?;
    sock.set_nonblocking(true)?;
    sock.bind(&p.listen.into())?;
    sock.listen(16)?;
    let creds = std::path::PathBuf::from(
        std::env::var_os("CREDENTIALS_DIRECTORY").ok_or("TLS credentials")?,
    );
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| "TLS provider")?;
    let tls =
        axum_server::tls_rustls::RustlsConfig::from_pem_file(creds.join("cert"), creds.join("key"))
            .await?;
    let app = Arc::new(Inbox {
        policy: p,
        web,
        data: Mutex::new(Data {
            key,
            ..Default::default()
        }),
    });
    let path = "/run/phone-inbox/submit";
    if Path::new(path).exists() {
        fs::remove_file(path)?
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o666))?;
    let inbox = app.clone();
    tokio::spawn(async move {
        let slots = Arc::new(tokio::sync::Semaphore::new(16));
        while let Ok((stream, _)) = listener.accept().await {
            let Ok(slot) = slots.clone().try_acquire_owned() else {
                continue;
            };
            let app = inbox.clone();
            tokio::spawn(async move {
                let _slot = slot;
                let _ = local(stream, app).await;
            });
        }
    });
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
mod tests {
    use super::*;
    fn sample() -> (Job, oneshot::Receiver<bool>) {
        let (tx, rx) = oneshot::channel();
        (
            Job {
                account: "service".into(),
                description: json!({}),
                until: Instant::now() + WINDOW,
                decision: Some(tx),
                challenge: None,
                phase: "Pending",
            },
            rx,
        )
    }
    #[test]
    fn exact_peer() {
        let p = Policy {
            domain: "node.test".into(),
            listen: "100.64.0.1:8443".parse().unwrap(),
            phone: "100.64.0.2".parse().unwrap(),
            node: "device".into(),
            owner: 17,
            host: "desktop".into(),
            requester: "test".into(),
            accounts: BTreeMap::new(),
        };
        assert!(p.matches(&json!({"StableID":"device","User":17})));
        for v in [
            json!({"StableID":"other","User":17}),
            json!({"StableID":"device","User":99}),
            json!({"StableID":"device","User":17,"Expired":true}),
        ] {
            assert!(!p.matches(&v))
        }
    }
    #[test]
    fn single_use() {
        let (mut a, mut ra) = sample();
        let (mut b, mut rb) = sample();
        a.consume(true).unwrap();
        assert!(a.consume(true).is_err());
        assert!(ra.try_recv().unwrap());
        assert!(rb.try_recv().is_err());
        b.consume(false).unwrap();
        assert!(!rb.try_recv().unwrap());
        assert!(b.consume(true).is_err());
    }
    #[test]
    fn cancel_and_expire() {
        let (mut a, rx) = sample();
        drop(rx);
        assert!(a.consume(true).is_err());
        let (mut b, _rx) = sample();
        b.until = Instant::now();
        assert!(b.consume(true).is_err());
    }
    #[test]
    fn verified_registration() {
        let web = WebauthnBuilder::new(
            "desktop.test",
            &Url::parse("https://desktop.test:8443").unwrap(),
        )
        .unwrap()
        .build()
        .unwrap();
        let opts = || {
            json!(
                web.start_passkey_registration(Uuid::new_v4(), "test", "test", None)
                    .unwrap()
                    .0
            )
        };
        let a = opts();
        let b = opts();
        assert_eq!(
            a["publicKey"]["authenticatorSelection"]["userVerification"],
            "required"
        );
        assert_ne!(a["publicKey"]["challenge"], b["publicKey"]["challenge"]);
    }
}
