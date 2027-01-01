use super::{AsyncBufReadExt, BUS, BufReader, Result, StreamExt, Value, json};
pub(super) fn transport_snapshot(
    raw: &str,
    instance: &mut Option<String>,
    revision: &mut u64,
    generation: &str,
) -> Option<String> {
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let next = value["instance"].as_str()?;
    if next.len() != 32
        || !next
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return None;
    }
    let number = value["revision"]
        .as_u64()
        .filter(|number| *number > 0 && *number <= 9_007_199_254_740_991)?;
    if instance.as_ref().is_some_and(|previous| previous != next) || number <= *revision {
        return None;
    }
    *instance = Some(next.to_owned());
    *revision = number;
    value["transport"] = json!(generation);
    Some(value.to_string())
}
async fn probe_liveness(
    proxy: &zbus::Proxy<'_>,
    instance: Option<&str>,
    generation: &str,
) -> Option<Value> {
    let raw = proxy.call::<_, _, String>("Probe", &()).await.ok()?;
    let raw = raw.as_str();
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let until = value["commandUntil"].as_u64()?;
    if value["instance"].as_str() != instance || !(1..=9_007_199_254_740_991).contains(&until) {
        return None;
    }
    value["liveness"] = json!(true);
    value["transport"] = json!(generation);
    Some(value)
}

fn watch_generation(args: &[String]) -> Result<&str> {
    let generation = args.first().map(String::as_str).unwrap_or("");
    if generation.len() > 32 || !generation.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("Invalid notification watch generation".into());
    }
    Ok(generation)
}
pub(super) async fn watch(
    args: &[String],
    proxy: &zbus::Proxy<'_>,
    bus: &zbus::Proxy<'_>,
    owner: &str,
) -> Result<()> {
    let generation = watch_generation(args)?;
    let mut changes = proxy
        .receive_signal("Changed")
        .await
        .map_err(|e| e.to_string())?;
    let mut owners = bus
        .receive_signal("NameOwnerChanged")
        .await
        .map_err(|e| e.to_string())?;
    let initial: String = proxy
        .call("Snapshot", &())
        .await
        .map_err(|e| e.to_string())?;
    let mut instance = None;
    let mut revision = 0;
    if let Some(state) = transport_snapshot(&initial, &mut instance, &mut revision, generation) {
        println!("{state}");
    }
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut heartbeat = tokio::time::interval(std::time::Duration::from_millis(400));
    loop {
        tokio::select! {
            _=heartbeat.tick()=>{
                if let Some(value) = probe_liveness(proxy, instance.as_deref(), generation).await {
                    println!("{value}");
                } else {
                    println!("{}", json!({"error":"Notification service is unavailable","transport":generation}));
                    break;
                }
            },
            line=lines.next_line()=>match line.map_err(|e|e.to_string())? {
                Some(line) => if proxy.call::<_, _, ()>("Command", &(line,)).await.is_err() {
                    println!("{}", json!({"error":"Notification request failed","transport":generation}));
                },
                None=>break,
            },
            message=changes.next()=>match message {
                Some(message)=>if let Ok((raw,))=message.body().deserialize::<(String,)>() {
                    if let Some(state) = transport_snapshot(&raw, &mut instance, &mut revision, generation) {
                        println!("{state}");
                    }
                },
                None=>break,
            },
            message=owners.next()=>if let Some(message)=message {
                if let Ok((name,old,new))=message.body().deserialize::<(String,String,String)>() {
                    if name==BUS && old==owner && new!=owner {break;}
                }
            }
        }
    }
    Ok(())
}
