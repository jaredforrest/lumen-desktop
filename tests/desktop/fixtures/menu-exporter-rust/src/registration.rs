use super::*;

async fn register(
    menu: Menu,
    xid: u32,
    ready_tx: &mpsc::Sender<std::result::Result<(), String>>,
) -> Result<()> {
    let connection = zbus::connection::Builder::session()?
        .name("org.lumen.TestMenuExporter")?
        .serve_at("/Menu", menu.clone())?
        .serve_at("/Menu", Control(menu))?
        .build()
        .await?;
    let registrar = zbus::Proxy::new(
        &connection,
        "com.canonical.AppMenu.Registrar",
        "/com/canonical/AppMenu/Registrar",
        "com.canonical.AppMenu.Registrar",
    )
    .await?;
    registrar
        .call::<_, _, ()>("RegisterWindow", &(xid, ObjectPath::try_from("/Menu")?))
        .await?;
    ready_tx.send(Ok(())).ok();
    std::future::pending::<()>().await;
    Ok(())
}

pub(super) fn start(menu: Menu, xid: u32) -> Result<()> {
    let (ready_tx, ready_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let result = register(menu, xid, &ready_tx).await;
            if let Err(error) = result {
                let _ = ready_tx.send(Err(error.to_string()));
            }
        });
    });
    ready_rx
        .recv()?
        .map_err(|error| format!("D-Bus registration: {error}"))?;
    Ok(())
}
