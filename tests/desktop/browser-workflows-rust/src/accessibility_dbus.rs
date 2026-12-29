//! Private AT-SPI D-Bus implementation with one bounded future per provider call.
use crate::accessibility::{Observer, Provider};
use crate::{Result, fail};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::runtime::{Builder, Runtime};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, Proxy};

pub struct BusProvider {
    runtime: Runtime,
    connection: Connection,
}
fn remaining(deadline: Instant) -> Result<Duration> {
    let time = deadline.saturating_duration_since(Instant::now());
    if time.is_zero() {
        Err(fail(
            "Private accessibility observation exceeded its budget",
        ))
    } else {
        Ok(time)
    }
}
impl BusProvider {
    pub fn snapshot(&mut self) -> Result<Vec<Value>> {
        let start = Instant::now();
        Observer {
            provider: self,
            clock: || start.elapsed().as_secs_f64(),
        }
        .snapshot()
    }
    pub fn connect(address: &str) -> Result<Self> {
        if !address.starts_with("unix:path=/run/fixture/") {
            return Err(fail("Explicit private accessibility bus required"));
        }
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let builder = zbus::connection::Builder::address(address)?;
        let connection = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), builder.build()).await
        })??;
        Ok(Self {
            runtime,
            connection,
        })
    }
    fn call<T>(
        &self,
        timeout: Duration,
        future: impl Future<Output = zbus::Result<T>>,
    ) -> Result<T> {
        Ok(self
            .runtime
            .block_on(async { tokio::time::timeout(timeout, future).await })??)
    }
    fn property(
        &self,
        reference: &(String, String),
        name: &str,
        timeout: Duration,
    ) -> Result<String> {
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        let name = name.to_owned();
        let value: OwnedValue = self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.freedesktop.DBus.Properties",
            )
            .await?;
            proxy
                .call("Get", &("org.a11y.atspi.Accessible", name.as_str()))
                .await
        })?;
        Ok(String::try_from(value)?)
    }
}
#[path = "accessibility_dbus/controls.rs"]
mod controls;
#[path = "accessibility_dbus/provider.rs"]
mod provider;
pub trait AccessibilityHost {
    fn launch(
        &mut self,
        command: &[String],
        log: &str,
        environment: &BTreeMap<String, String>,
    ) -> Result<u32>;
    fn wait_name(&mut self, address: &str, name: &str, owner_pid: u32) -> Result<()>;
}
pub fn start(
    prefix: &Path,
    environment: &mut BTreeMap<String, String>,
    host: &mut impl AccessibilityHost,
) -> Result<BusProvider> {
    let session = environment
        .get("DBUS_SESSION_BUS_ADDRESS")
        .ok_or("private session bus")?
        .clone();
    let launcher = prefix.join("libexec/at-spi-bus-launcher");
    let launcher_pid = host.launch(
        &[
            launcher.display().to_string(),
            "--launch-immediately".into(),
        ],
        "a11y-bus.log",
        environment,
    )?;
    host.wait_name(&session, "org.a11y.Bus", launcher_pid)?;
    let address = enable_accessibility(&session)?;
    environment.insert("AT_SPI_BUS_ADDRESS".into(), address.clone());
    environment.insert("GTK_A11Y".into(), "atspi".into());
    environment.insert(
        "GTK_MODULES".into(),
        prefix
            .join("lib/gtk-2.0/modules/libatk-bridge.so")
            .display()
            .to_string(),
    );
    environment.insert("NO_AT_BRIDGE".into(), "0".into());
    let registry = prefix.join("libexec/at-spi2-registryd");
    let registry_pid = host.launch(
        &[registry.display().to_string()],
        "a11y-registry.log",
        environment,
    )?;
    host.wait_name(&address, "org.a11y.atspi.Registry", registry_pid)?;
    BusProvider::connect(&address)
}

fn enable_accessibility(session: &str) -> Result<String> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let builder = zbus::connection::Builder::address(session)?;
    let connection = runtime.block_on(async {
        tokio::time::timeout(Duration::from_millis(500), builder.build()).await
    })??;
    let address: String = runtime.block_on(async {
        tokio::time::timeout(Duration::from_millis(500), async {
            let status = Proxy::new(
                &connection,
                "org.a11y.Bus",
                "/org/a11y/bus",
                "org.a11y.Status",
            )
            .await?;
            status.set_property("IsEnabled", true).await?;
            let proxy =
                Proxy::new(&connection, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus").await?;
            proxy.call("GetAddress", &()).await
        })
        .await
    })??;
    if !address.starts_with("unix:path=/run/fixture/") {
        return Err(fail("Accessibility bus escaped private runtime"));
    }
    Ok(address)
}
