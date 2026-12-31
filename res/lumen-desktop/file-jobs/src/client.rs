use super::{Duration, JobResult, UnixStream, Value, Write, endpoint, json, read_line};
pub(super) fn client() -> JobResult<Value> {
    let mut line = read_line(&mut std::io::stdin(), 1024 * 1024)?;
    line.push(b'\n');
    let mut conn = UnixStream::connect(endpoint()?).map_err(|error| error.to_string())?;
    conn.set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    conn.set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    conn.write_all(&line).map_err(|error| error.to_string())?;
    let line = read_line(&mut conn, 4 * 1024 * 1024)?;
    serde_json::from_slice(&line).map_err(|error| error.to_string())
}

fn trash_client_reply(line: &[u8]) -> Value {
    let parsed = serde_json::from_slice::<Value>(line);
    let id = parsed
        .as_ref()
        .ok()
        .and_then(|value| value.get("id"))
        .cloned()
        .unwrap_or(Value::Null);
    let result = (|| -> JobResult<Value> {
        let mut request = parsed.map_err(|error| error.to_string())?;
        let object = request
            .as_object_mut()
            .ok_or("Invalid Trash request identity")?;
        let number = object
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("Invalid Trash request identity")?;
        if !(1..=9_007_199_254_740_991).contains(&number) {
            return Err("Invalid Trash request identity".into());
        }
        let action = object
            .get("action")
            .and_then(Value::as_str)
            .filter(|action| action.starts_with("trash-"))
            .ok_or("Unsupported Trash client request")?
            .to_owned();
        object.remove("id");
        let mut conn = UnixStream::connect(endpoint()?).map_err(|error| error.to_string())?;
        conn.set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        conn.set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        writeln!(conn, "{request}").map_err(|error| error.to_string())?;
        let response = read_line(&mut conn, 4 * 1024 * 1024)?;
        let mut value =
            serde_json::from_slice::<Value>(&response).map_err(|error| error.to_string())?;
        let reply = value
            .as_object_mut()
            .ok_or("Invalid Trash service response")?;
        if let Some(error) = reply.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        reply.insert("id".into(), json!(number));
        reply.insert("action".into(), json!(action));
        Ok(value)
    })();
    result.unwrap_or_else(
        |error| json!({"id":id,"error":error.chars().take(1024).collect::<String>()}),
    )
}

pub(super) fn trash_client() -> JobResult<()> {
    let mut stdin = std::io::stdin().lock();
    loop {
        let line = match read_line(&mut stdin, 1024 * 1024 - 1) {
            Ok(line) => line,
            Err(error) if error == "File operation request is too large" => {
                println!(
                    "{}",
                    json!({"id":null,"error":"Trash request exceeds its declared limit"})
                );
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        if line.is_empty() {
            return Ok(());
        }
        println!("{}", trash_client_reply(&line));
        std::io::stdout()
            .flush()
            .map_err(|error| error.to_string())?;
    }
}
