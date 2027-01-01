use super::{
    Broker, ConnectInfo, Decision, Form, HeaderMap, Html, Instant, IntoResponse, Phase, Response,
    Shared, SocketAddr, State, StatusCode,
};
use axum::http::HeaderValue;
pub(super) fn escaped(s: &str) -> String {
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
            "default-src 'none'; style-src 'unsafe-inline'; \
             frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
        ),
    ] {
        r.headers_mut().insert(k, HeaderValue::from_static(v));
    }
    r
}
fn page(b: &Broker) -> Response {
    let Ok(g) = b.state() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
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
            <input aria-label="Approval code" placeholder="6-digit code" name="code" type="text"
                   inputmode="numeric" autocomplete="off" required pattern="[0-9]{{6}}" maxlength="6">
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
                .insert("refresh", HeaderValue::from_static("3; url=/"));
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
pub(super) fn headers_ok(h: &HeaderMap, listen: SocketAddr, post: bool) -> bool {
    let only = |k: &str, v: &str| {
        let mut it = h.get_all(k).iter();
        it.next().is_some_and(|x| x == v) && it.next().is_none()
    };
    only("host", &listen.to_string()) && (!post || only("origin", &format!("http://{listen}")))
}
pub(super) async fn show(
    State(b): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
) -> Response {
    if !headers_ok(&h, b.policy.listen, false) || !b.policy.verify(addr).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    page(&b)
}
pub(super) async fn submit(
    State(b): State<Shared>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Form(d): Form<Decision>,
) -> Response {
    if !headers_ok(&h, b.policy.listen, true) || !b.policy.verify(addr).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    {
        let Ok(mut gate) = b.state() else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        if !gate.decide(&d, Instant::now()) && gate.token != d.token {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    page(&b)
}
