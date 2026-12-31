use super::{
    App, Arc, AsyncReadExt, AsyncWriteExt, Command, Duration, Error, Json,
    Path, PermissionsExt, State, UnixListener, UnixStream, Value, decide, fs, list, timeout,
};

async fn review_uid() -> Result<u32, Error> {
    let identity = Command::new("id")
        .args(["-u", "lumen-review"])
        .output()
        .await?;
    let uid: u32 = std::str::from_utf8(&identity.stdout)?.trim().parse()?;
    if !identity.status.success() || uid == 0 {
        return Err("review user missing".into());
    }
    Ok(uid)
}

async fn handle(mut stream: UnixStream, state: App) -> Result<(), Error> {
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
}

pub(super) async fn serve(app: App) -> Result<(), Error> {
    let api = "/run/phone-inbox/api";
    if Path::new(api).exists() {
        fs::remove_file(api)?;
    }
    let listener = UnixListener::bind(api)?;
    fs::set_permissions(api, fs::Permissions::from_mode(0o666))?;
    let uid = review_uid().await?;
    let slots = Arc::new(tokio::sync::Semaphore::new(8));
    loop {
        let (stream, _) = listener.accept().await?;
        if stream.peer_cred()?.uid() != uid {
            continue;
        }
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let state = app.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let _ = timeout(Duration::from_secs(8), handle(stream, state)).await;
        });
    }
}
