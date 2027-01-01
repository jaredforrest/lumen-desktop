use super::*;

const BUS:(&str,&str,&str)=("org.freedesktop.DBus","/org/freedesktop/DBus","org.freedesktop.DBus");

async fn bus_call<T, B>(
    conn: &Connection,
    (dest,path,interface): (&str,&str,&str),
    method: &str,
    body: &B,
) -> Result<T>
where
    T: serde::de::DeserializeOwned + zbus::zvariant::Type,
    B: serde::ser::Serialize + zbus::zvariant::Type,
{
    let proxy = zbus::Proxy::new(conn, dest, path, interface).await?;
    Ok(proxy.call(method, body).await?)
}
async fn owner(conn: &Connection) -> bool {
    bus_call::<bool, _>(
        conn,
        BUS,
        "NameHasOwner",
        &(NAME,),
    )
    .await
    .unwrap_or(false)
}
pub(super) async fn wait_owner(conn: &Connection, present: bool) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if owner(conn).await == present {
            return Ok(());
        }
        sleep(Duration::from_millis(20)).await;
    }
    Err(format!("Private {PROVIDER} provider did not reach expected owner state").into())
}
pub(super) async fn set_case(conn: &Connection, value: &str) -> Result<()> {
    bus_call::<(), _>(
        conn,
        (NAME,ROOT,TEST_INTERFACE),
        "SetCase",
        &(value,),
    )
    .await
}

pub(super) async fn connect(address: &str) -> Result<Connection> {
    let conn = zbus::connection::Builder::address(address)?.build().await?;
    let names: Vec<String> = bus_call(
        &conn,
        BUS,
        "ListActivatableNames",
        &(),
    )
    .await?;
    expect(
        names == ["org.freedesktop.DBus"],
        &format!("Private {PROVIDER} bus can activate non-bus services"),
    )?;
    Ok(conn)
}
