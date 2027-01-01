fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn wait<T>(label: &str, mut predicate: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(Some(value)) = predicate() {
            return Ok(value);
        }
        if Instant::now() > end {
            return Err(fail(format!("Timed out {label}")));
        }
        thread::sleep(Duration::from_millis(25));
    }
}
#[derive(Clone)]
struct Opt {
    mode: String,
    atspi: PathBuf,
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    inside: bool,
    extras: BTreeMap<String, String>,
    effects: bool,
}
struct ChildProcess(Child);
struct Harness {
    opt: Opt,
    env: BTreeMap<String, String>,
    runtime: PathBuf,
    processes: Vec<ChildProcess>,
    a11y: Option<Connection>,
    rt: Runtime,
}
impl Harness {
    fn find_named(&self, a11y: &Connection, name: &str) -> Result<Option<(String, String)>> {
        let mut pending = std::collections::VecDeque::from([(
            "org.a11y.atspi.Registry".to_string(),
            "/org/a11y/atspi/accessible/root".to_string(),
        )]);
        let mut seen = std::collections::HashSet::new();
        while let Some(reference) = pending.pop_front() {
            if !seen.insert(reference.clone()) || reference.1 == "/org/a11y/atspi/null" {
                continue;
            }
            if seen.len() > 1000 {
                return Err(fail("AT-SPI tree bound"));
            }
            let found = self.rt.block_on(async {
                let proxy = Proxy::new(
                    a11y,
                    reference.0.as_str(),
                    reference.1.as_str(),
                    "org.freedesktop.DBus.Properties",
                )
                .await?;
                let value: zbus::zvariant::OwnedValue = proxy
                    .call("Get", &("org.a11y.atspi.Accessible", "Name"))
                    .await?;
                zbus::Result::Ok(
                    String::try_from(value)
                        .map_err(|error| zbus::Error::Failure(error.to_string()))?,
                )
            });
            if found.ok().as_deref() == Some(name) {
                return Ok(Some(reference));
            }
            let children: Result<Vec<(String, zbus::zvariant::OwnedObjectPath)>> =
                self.rt.block_on(async {
                    let proxy = Proxy::new(
                        a11y,
                        reference.0.as_str(),
                        reference.1.as_str(),
                        "org.a11y.atspi.Accessible",
                    )
                    .await?;
                    Ok(proxy.call("GetChildren", &()).await?)
                });
            if let Ok(children) = children {
                pending.extend(
                    children
                        .into_iter()
                        .map(|(owner, path)| (owner, path.to_string())),
                );
            }
        }
        Ok(None)
    }
}
