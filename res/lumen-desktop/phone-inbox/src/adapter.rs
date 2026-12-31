use super::{
    App, Arc, AsyncReadExt, AsyncWriteExt, BTreeMap, Command, Digest, Duration, Error, Instant,
    Job, MAX, Path, PermissionsExt, Sha256, UnixListener, UnixStream, Uuid, Value,
    WINDOW, fs, oneshot, timeout,
};
// Only finalized history is disposable. Jobs may have consumed their
// one-shot sender while their worker is still reporting an outcome.
pub(super) fn make_room(jobs: &mut BTreeMap<String, Job>) -> bool {
    if jobs.len() < 12 {
        return true;
    }
    let oldest = jobs
        .iter()
        .filter(|(_, j)| {
            j.description.is_null()
                && j.decision.is_none()
                && matches!(
                    j.phase,
                    "Cancelled" | "Expired" | "Interrupted" | "Completed" | "Failed" | "Denied"
                )
        })
        .min_by_key(|(_, j)| j.until)
        .map(|(id, _)| id.clone());
    if let Some(id) = oldest {
        jobs.remove(&id);
    }
    jobs.len() < 12
}
pub(super) fn can_submit(jobs: &BTreeMap<String, Job>, account: &str, request: &Value) -> bool {
    let native = |value: &Value| {
        account == "root"
            && value["protocol"] == "native-prompt-v1"
            && value["workerOptions"].is_object()
            && value["review"].is_object()
    };
    let mut count = 0;
    for job in jobs.values().filter(|j| {
        j.account == account
            && (j.pending() || matches!(j.phase, "Running" | "Verifying" | "Approved"))
    }) {
        count += 1;
        if count >= 4 || !native(request) || !native(&job.description) {
            return false;
        }
    }
    true
}

async fn adapter_account(client: &UnixStream, app: &App) -> Result<String, Error> {
    let uid = client.peer_cred()?.uid();
    let identity = Command::new("id")
        .args(["-nu", &uid.to_string()])
        .output()
        .await?;
    let account = std::str::from_utf8(&identity.stdout)?.trim().to_owned();
    if !identity.status.success() || !app.policy.accounts.contains_key(&account) {
        return Err("unregistered adapter".into());
    }
    Ok(account)
}
fn submit(
    app: &App,
    account: String,
    id: &str,
    description: Value,
) -> Result<oneshot::Receiver<bool>, Error> {
    let (tx, rx) = oneshot::channel();
    let mut d = app.data.lock().unwrap();
    d.jobs.retain(|_, j| {
        j.decision.is_some()
            || matches!(j.phase, "Running" | "Verifying")
            || j.phase == "Approved"
            || Instant::now() < j.until
    });
    if d.key.is_none() || !can_submit(&d.jobs, &account, &description) || !make_room(&mut d.jobs) {
        return Err("unavailable".into());
    }
    d.jobs.insert(
        id.to_owned(),
        Job {
            account,
            description,
            until: Instant::now() + WINDOW,
            decision: Some(tx),
            challenge: None,
            proof: None,
            phase: "Pending",
        },
    );
    Ok(rx)
}
pub(super) async fn local(mut client: UnixStream, app: App) -> Result<(), Error> {
    let account = adapter_account(&client, &app).await?;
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
    let rx = submit(&app, account, &id, description)?;
    let _ = client.write_all(b"PENDING\n").await;
    let phase = tokio::select! {
        _=client.read_u8()=>"Cancelled",
        _=tokio::time::sleep(WINDOW)=>"Expired",
        choice=rx=>if choice==Ok(true) {
            let reply = {
                let mut data = app.data.lock().unwrap();
                let job = data.jobs.get_mut(&id).unwrap();
                job.phase="Running";
                job.proof.take().unwrap_or_else(|| b"APPROVED\n".to_vec())
            };
            if client.write_all(&reply).await.is_err(){"Interrupted"}
            else{match timeout(Duration::from_secs(2800),client.read_u8()).await{Ok(Ok(1))=>"Completed",
                    Ok(Ok(0))=>"Failed",_=>"Interrupted"}}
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
pub(super) fn start_adapter(app: &App) -> Result<(), Error> {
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

    Ok(())
}
