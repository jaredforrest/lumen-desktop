use super::*;
pub(super) async fn gate(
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
pub(super) async fn list(State(app): State<App>) -> Json<Value> {
    let d = app.data.lock().unwrap();
    let jobs:Vec<_>=d.jobs.iter().map(|(id,j)|json!({"id":id,"title":app.policy.accounts[&j.account],"status":j.phase,"pending":j.pending(),"seconds":j.until.saturating_duration_since(Instant::now()).as_secs()})).collect();
    Json(
        json!({"host":app.policy.host,"user":app.policy.requester,"paired":d.key.is_some(),"enroll":decision::enrollment(),"jobs":jobs}),
    )
}
