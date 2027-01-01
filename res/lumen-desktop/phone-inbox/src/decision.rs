use super::{
    App, Data, Deserialize, Duration, Instant, Job, Json, MetadataExt, Passkey, State, StatusCode,
    Uuid, Value, WINDOW, fs, json,
};
pub(super) fn enrollment() -> bool {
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    id: String,
    action: String,
    credential: Option<Value>,
}
pub(super) async fn decide(
    State(app): State<App>,
    Json(input): Json<Input>,
) -> Result<Json<Value>, StatusCode> {
    let mut d = app.state().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let bad = StatusCode::FORBIDDEN;
    if input.action == "enroll" && input.id.is_empty() && d.key.is_none() && enrollment() {
        return register(&app, &mut d, input.credential);
    }
    let key = d.key.clone().ok_or(bad)?;
    let job = d.jobs.get_mut(&input.id).ok_or(StatusCode::GONE)?;
    if !job.pending() {
        return Err(StatusCode::GONE);
    }
    if input.action == "review" {
        return Ok(Json(job.description.clone()));
    }
    authorize(&app, key, job, input)
}
fn register(app: &App, d: &mut Data, credential: Option<Value>) -> Result<Json<Value>, StatusCode> {
    let bad = StatusCode::FORBIDDEN;
    if let Some(response) = credential {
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
    d.registration = Some((Instant::now() + Duration::from_secs(300), state));
    return Ok(Json(json!(opts)));
}

fn authorize(
    app: &App,
    key: Passkey,
    job: &mut Job,
    input: Input,
) -> Result<Json<Value>, StatusCode> {
    let bad = StatusCode::FORBIDDEN;
    let yes = match input.action.as_str() {
        "approve" => true,
        "deny" => false,
        _ => return Err(bad),
    };
    // The worker generates its own challenge and verifies the assertion.
    // A relay response alone must never authenticate a proof-aware worker.
    if yes && let Some(options) = job.description.get("workerOptions") {
        let Some(response) = input.credential else {
            return Ok(Json(options.clone()));
        };
        return submit_worker_proof(job, response);
    }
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

fn submit_worker_proof(job: &mut Job, response: Value) -> Result<Json<Value>, StatusCode> {
    let bad = StatusCode::FORBIDDEN;
    let mut proof = serde_json::to_vec(&response).map_err(|_| bad)?;
    if proof.len() > 16384 || !response.is_object() {
        return Err(bad);
    }
    proof.push(b'\n');
    job.proof = Some(proof);
    job.consume(true)?;
    job.phase = "Verifying";
    Ok(Json(json!({"ok":true})))
}
