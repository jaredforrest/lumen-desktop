use super::{
    Deserialize, Duration, Provider, Result, Serialize, Value, exchange, hash, json, valid_text,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Advertisement {
    schema: u8,
    generation: String,
    label: String,
    state: String,
    detail: String,
    actions: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Destination {
    id: String,
    label: String,
    pub(super) state: String,
    detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<String>,
    pub(super) fingerprint: String,
}

fn nearby_status(p: &Provider, raw: &[u8]) -> Result<(String, String, String, String)> {
    #[derive(Deserialize)]
    struct Status {
        available: bool,
        #[serde(rename = "canSend")]
        can_send: bool,
        detail: Option<String>,
    }
    let s: Status = serde_json::from_slice(raw).map_err(|_| "Invalid provider advertisement")?;
    let ready = s.available && s.can_send;
    Ok((
        if ready { "ready" } else { "unavailable" }.to_string(),
        p.label.clone(),
        s.detail.filter(|s| !s.is_empty()).unwrap_or(
            if ready {
                "Ready to choose a recipient"
            } else {
                "Open provider application or refresh destinations"
            }
            .into(),
        ),
        format!(
            "configured-{}",
            hash(p.executable.as_os_str().as_encoded_bytes())
        ),
    ))
}
pub(super) fn describe(p: &Provider) -> Result<Destination> {
    let raw = exchange(
        &p.executable,
        if p.mode == "nearby" {
            "status"
        } else {
            "share-describe"
        },
        None,
        Duration::from_millis(750),
    )?;
    let (state, label, detail, generation) = if p.mode == "nearby" {
        nearby_status(p, &raw)?
    } else {
        let s: Advertisement =
            serde_json::from_slice(&raw).map_err(|_| "Invalid provider advertisement")?;
        if s.schema != 1 || s.actions != ["files"] {
            return Err("Invalid provider advertisement".into());
        }
        (s.state, s.label, s.detail, s.generation)
    };
    if !matches!(state.as_str(), "ready" | "offline" | "unavailable")
        || !valid_text(&label, 80)
        || !valid_text(&detail, 160)
        || !valid_text(&generation, 128)
    {
        return Err("Invalid provider advertisement".into());
    }
    let mut row = Destination {
        id: p.id.clone(),
        label,
        state,
        detail,
        generation: Some(generation),
        fingerprint: String::new(),
    };
    row.fingerprint =
        hash(&serde_json::to_vec(&(p, &row)).map_err(|_| "Invalid provider description")?);
    Ok(row)
}
pub(super) fn listing(providers: &[Provider]) -> Value {
    let destinations = providers
        .iter()
        .map(|p| {
            describe(p).unwrap_or_else(|_| Destination {
                id: p.id.clone(),
                label: p.label.clone(),
                state: "unavailable".into(),
                detail: "Provider unavailable. Open its application, then refresh destinations."
                    .into(),
                generation: None,
                fingerprint: String::new(),
            })
        })
        .collect::<Vec<_>>();
    json!({"schema":1,"destinations":destinations})
}
