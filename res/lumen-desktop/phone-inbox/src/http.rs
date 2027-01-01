use super::{
    App, Arc, AsyncReadExt, AsyncWriteExt, ConnectInfo, DefaultBodyLimit, Duration, Error, Html,
    Instant, IntoResponse, Json, MAX, Next, Policy, Request, Response, Router, SocketAddr, State,
    StatusCode, UnixStream, Uuid, Value, decision, get, json, listen, middleware, post, timeout,
    tls_config,
};
pub(super) fn exact_authority(req: &Request, expected: &str) -> bool {
    let authority = req.uri().authority().map(|a| a.as_str());
    let mut hosts = req.headers().get_all("host").iter();
    let host = hosts.next();
    (authority.is_some() || host.is_some())
        && hosts.next().is_none()
        && authority.is_none_or(|v| v == expected)
        && host.is_none_or(|v| v.as_bytes() == expected.as_bytes())
}
pub(super) async fn gate(
    State(app): State<Arc<Policy>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let origin = app.origin();
    let headers = req.headers();
    if !exact_authority(&req, &origin[8..])
        || (req.method() == "POST"
            && headers.get("origin").and_then(|v| v.to_str().ok()) != Some(&origin))
        || !app.verified(addr.ip()).await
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
            "default-src 'none'; script-src 'nonce-__NONCE__'; connect-src 'self'; style-src 'unsafe-inline'; \
             frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        let Ok(value) = v.replace("__NONCE__", &nonce).parse() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        res.headers_mut().insert(k, value);
    }
    res
}
pub(super) async fn list(State(app): State<App>) -> Result<Json<Value>, StatusCode> {
    let d = app.state().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let mut jobs = Vec::with_capacity(d.jobs.len());
    for (id, job) in &d.jobs {
        let title = app
            .policy
            .accounts
            .get(&job.account)
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        jobs.push(json!({
            "id":id, "title":title, "status":job.phase, "pending":job.pending(),
            "seconds":job.until.saturating_duration_since(Instant::now()).as_secs()
        }));
    }
    Ok(Json(json!({
        "host":app.policy.host, "user":app.policy.requester, "paired":d.key.is_some(),
        "enroll":decision::enrollment(), "jobs":jobs
    })))
}
// The TLS service serves immutable HTML and accepts bounded JSON only.
// The relay cannot supply HTML, cookies, headers or redirects.
async fn relay(body: Vec<u8>) -> Result<Json<Value>, StatusCode> {
    exchange("/run/phone-inbox/api", body, 10).await
}
async fn exchange(path: &str, body: Vec<u8>, seconds: u64) -> Result<Json<Value>, StatusCode> {
    let result = timeout(Duration::from_secs(seconds), async {
        let mut stream = UnixStream::connect(path).await?;
        stream.write_u32(body.len() as u32).await?;
        stream.write_all(&body).await?;
        let status = stream.read_u16().await?;
        let len = stream.read_u32().await? as usize;
        if len > MAX {
            return Err::<_, Error>("response too large".into());
        }
        let mut data = vec![0; len];
        stream.read_exact(&mut data).await?;
        Ok((status, serde_json::from_slice::<Value>(&data)?))
    })
    .await;
    match result {
        Ok(Ok((200, v))) => Ok(Json(v)),
        Ok(Ok((410, _))) => Err(StatusCode::GONE),
        Ok(Ok((403, _))) => Err(StatusCode::FORBIDDEN),
        _ => Err(StatusCode::BAD_GATEWAY),
    }
}
pub(super) async fn review_server(p: Policy) -> Result<(), Error> {
    if p.listen.port() != 443 {
        return Err("review requires HTTPS default port".into());
    }
    let sock = listen(&p)?;
    let tls = tls_config().await?;
    let app = Arc::new(p);
    let router = Router::new()
        .route(
            "/",
            get(
                |axum::Extension(nonce): axum::Extension<String>| async move {
                    Html(
                        include_str!(concat!(env!("OUT_DIR"), "/index.html"))
                            .replace("__NONCE__", &nonce),
                    )
                },
            ),
        )
        .route(
            "/pair",
            post(|Json(v): Json<Value>| {
                exchange("/run/phone-pair/socket", v.to_string().into_bytes(), 125)
            }),
        )
        .route("/requests", get(|| relay(Vec::new())))
        .route(
            "/decision",
            post(|Json(v): Json<Value>| relay(v.to_string().into_bytes())),
        )
        .layer(DefaultBodyLimit::max(32768))
        .layer(middleware::from_fn_with_state(app.clone(), gate))
        .with_state(app);
    axum_server::from_tcp_rustls(sock.into(), tls)?
        .serve(router.into_make_service_with_connect_info::<SocketAddr>())
        .await?;
    Ok(())
}
