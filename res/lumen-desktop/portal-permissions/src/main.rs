use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::OwnedValue;

const NAME: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";
const SCOPE: &str = "These are saved portal decisions, not a list of active capture. Native apps can have access \
    outside portals. Microphone access is not managed here.";
const CATALOGUE: &[(&str, Option<&str>, &str)] = &[
    ("devices", Some("camera"), "Camera"),
    ("screenshot", Some("screenshot"), "Screenshots"),
    ("screencast", None, "Saved screen sharing"),
    ("remote-desktop", None, "Saved remote desktop"),
];

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn tuple3(a: &str, b: &str, c: &str) -> String {
    format!("[{}, {}, {}]", json!(a), json!(b), json!(c))
}
fn identity(table: &str, resource: &str, app: &str) -> String {
    digest(&tuple3(table, resource, app))
}
fn revision(owner: &str, id: &str, permissions: &[String]) -> String {
    let values = permissions
        .iter()
        .map(|value| json!(value).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    digest(&format!("[{}, {}, [{}]]", json!(owner), json!(id), values))
}
fn safe_name(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 512 && !value.chars().any(|ch| ch.is_control())
}
fn unavailable(message: &str) -> Value {
    json!({"available":false,"rows":[],"scope":SCOPE,"error":message})
}
fn not_found(error: &zbus::Error) -> bool {
    matches!(error, zbus::Error::MethodError(name, _, _) if name.as_str() == "org.freedesktop.portal.Error.NotFound")
}

async fn call<R, B>(proxy: &zbus::Proxy<'_>, name: &str, body: &B) -> Result<R, zbus::Error>
where
    R: for<'de> zbus::zvariant::DynamicDeserialize<'de>,
    B: serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    match tokio::time::timeout(Duration::from_secs(4), proxy.call(name, body)).await {
        Ok(result) => result,
        Err(_) => Err(zbus::Error::Failure("Portal request timed out".into())),
    }
}

#[derive(Clone)]
struct Target {
    table: String,
    resource: String,
    app: String,
    values: Vec<String>,
}

struct Provider {
    conn: zbus::Connection,
    owner: String,
    version: u32,
}

impl Provider {
    async fn new() -> Result<Self, String> {
        let conn = zbus::Connection::session()
            .await
            .map_err(|error| error.to_string())?;
        let bus = zbus::Proxy::new(
            &conn,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await
        .map_err(|error| error.to_string())?;
        let owner: String = call(&bus, "GetNameOwner", &(NAME,))
            .await
            .map_err(|error| error.to_string())?;
        if !owner.starts_with(':') {
            return Err("Permission provider owner is unavailable".into());
        }
        let properties = zbus::Proxy::new(
            &conn,
            owner.as_str(),
            PATH,
            "org.freedesktop.DBus.Properties",
        )
        .await
        .map_err(|error| error.to_string())?;
        let value: OwnedValue = call(&properties, "Get", &(NAME, "version"))
            .await
            .map_err(|error| error.to_string())?;
        let version = u32::try_from(value).map_err(|error| error.to_string())?;
        Ok(Self {
            conn,
            owner,
            version,
        })
    }

    async fn proxy(&self) -> Result<zbus::Proxy<'_>, String> {
        zbus::Proxy::new(&self.conn, self.owner.as_str(), PATH, NAME)
            .await
            .map_err(|error| error.to_string())
    }

    async fn lookup(
        &self,
        table: &str,
        resource: &str,
    ) -> Result<HashMap<String, Vec<String>>, zbus::Error> {
        let proxy = self.proxy().await.map_err(zbus::Error::Failure)?;
        let (permissions, _metadata): (HashMap<String, Vec<String>>, OwnedValue) =
            call(&proxy, "Lookup", &(table, resource)).await?;
        Ok(permissions)
    }
}
mod catalogue;
mod change;
#[tokio::main]
async fn main() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut line = String::new();
    let input = BufReader::new(tokio::io::stdin())
        .read_line(&mut line)
        .await;
    let request = match input
        .ok()
        .and_then(|_| serde_json::from_str::<Value>(&line).ok())
        .filter(Value::is_object)
    {
        Some(value) => value,
        None => {
            println!("{}", unavailable("Invalid permission request."));
            return;
        }
    };
    let result = match Provider::new().await {
        Ok(provider) => {
            if request.get("action").and_then(Value::as_str) == Some("list") {
                provider.snapshot().await
            } else {
                provider.apply(&request).await
            }
        }
        Err(_) => Err(
            "The portal permission provider is unavailable or did not complete the request.".into(),
        ),
    };
    println!(
        "{}",
        match result {
            Ok(value) => value,
            Err(error) => unavailable(&error),
        }
    );
}
