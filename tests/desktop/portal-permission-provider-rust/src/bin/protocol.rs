//! End to end PermissionStore protocol acceptance on an activation-free private bus.
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use zbus::zvariant::OwnedValue;

const NAME: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}

struct Options {
    provider: PathBuf,
    client: PathBuf,
    inner: bool,
}
fn options() -> Result<Options> {
    let mut provider = None;
    let mut client = None;
    let mut inner = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--inner") => inner = true,
            Some("--provider") => {
                provider = Some(PathBuf::from(args.next().ok_or("Missing provider path")?))
            }
            Some("--client") => {
                client = Some(PathBuf::from(args.next().ok_or("Missing client path")?))
            }
            _ => return Err(fail("Unknown portal protocol option")),
        }
    }
    Ok(Options {
        provider: provider.ok_or("Missing provider")?,
        client: client.ok_or("Missing client")?,
        inner,
    })
}

fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let mut environment = env::vars().collect::<BTreeMap<_, _>>();
    environment.insert("HOME".into(), root.display().to_string());
    environment.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        environment.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for name in [
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
    ] {
        environment.remove(name);
    }
    environment
}

struct Provider {
    child: Child,
    log: PathBuf,
}
mod scenarios;
use scenarios::*;
async fn run_inner(options: &Options) -> Result<()> {
    let private = tempfile::tempdir()?;
    let root = private.path();
    let mut provider = Provider::start(&options.provider, root)?;
    let connection = zbus::Connection::session().await?;
    let (store, admin) = proxies(&connection).await?;
    missing(&store).await?;
    let mut changes = store.receive_signal("Changed").await?;
    let initial = snapshot_contents(options)?;
    let camera = unconfirmed(options, &initial)?;
    deny(options, &camera, &admin).await?;
    changed(&mut changes).await?;
    reset(options, &camera, &admin).await?;
    forget(options)?;
    legacy(options, &admin).await?;
    coverage(options, &admin).await?;
    restart(options, &mut provider, root)?;
    println!("PASS private PermissionStore protocol, exact target, signal and restart");
    Ok(())
}
#[tokio::main]
async fn main() {
    let result = options().and_then(|options| {
        if options.inner {
            Ok(options)
        } else {
            run_outer(&options).map(|_| options)
        }
    });
    let result = match result {
        Ok(options) if options.inner => run_inner(&options).await,
        Ok(_) => Ok(()),
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        eprintln!("portal protocol: {error}");
        std::process::exit(1);
    }
}
async fn proxies(
    connection: &zbus::Connection,
) -> Result<(zbus::Proxy<'static>, zbus::Proxy<'static>)> {
    let store = zbus::Proxy::new(connection, NAME, PATH, NAME).await?;
    let admin = zbus::Proxy::new(connection, NAME, PATH, "org.example.PermissionFixture").await?;
    Ok((store, admin))
}
