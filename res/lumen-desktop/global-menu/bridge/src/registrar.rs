use super::{
    Connection, Duration, Header, Instant, OwnedObjectPath, PATH, REG, Registrar, Registration,
    Runtime, Ui, interface,
};
impl Runtime {
    pub(super) async fn owner_changed(&self, conn: &Connection, name: &str, old: &str, new: &str) {
        if old.is_empty() || !new.is_empty() {
            return;
        }
        let removed = {
            let mut state = self.state.lock().await;
            let windows = state
                .registrations
                .iter()
                .filter_map(|(id, reg)| (reg.owner == name).then_some(*id))
                .collect::<Vec<_>>();
            for id in &windows {
                state.registrations.remove(id);
            }
            state.last_refresh = Instant::now() - Duration::from_secs(5);
            windows
        };
        for id in removed {
            let _ = conn
                .emit_signal(None::<&str>, PATH, REG, "WindowUnregistered", &(id,))
                .await;
        }
        self.queue_refresh();
    }
}
#[interface(name = "com.canonical.AppMenu.Registrar")]
impl Registrar {
    async fn register_window(
        &self,
        window: u32,
        path: OwnedObjectPath,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) {
        let Some(sender) = header.sender().map(|sender| sender.to_string()) else {
            return;
        };
        {
            let mut state = self.0.state.lock().await;
            state.epoch += 1;
            let epoch = state.epoch;
            state.registrations.insert(
                window,
                Registration {
                    owner: sender.clone(),
                    path: path.to_string(),
                    epoch,
                },
            );
            state.last_refresh = Instant::now() - Duration::from_secs(5);
        }
        let _ = conn
            .emit_signal(
                None::<&str>,
                PATH,
                REG,
                "WindowRegistered",
                &(window, sender, path),
            )
            .await;
        self.0.queue_refresh();
    }
    async fn unregister_window(
        &self,
        window: u32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) {
        let sender = header
            .sender()
            .map(|sender| sender.to_string())
            .unwrap_or_default();
        let removed = {
            let mut state = self.0.state.lock().await;
            if state
                .registrations
                .get(&window)
                .is_some_and(|reg| reg.owner == sender)
            {
                state.registrations.remove(&window);
                state.last_refresh = Instant::now() - Duration::from_secs(5);
                true
            } else {
                false
            }
        };
        if removed {
            let _ = conn
                .emit_signal(None::<&str>, PATH, REG, "WindowUnregistered", &(window,))
                .await;
        }
        self.0.queue_refresh();
    }
    async fn get_menu_for_window(&self, window: u32) -> (String, OwnedObjectPath) {
        let state = self.0.state.lock().await;
        let item = state.registrations.get(&window);
        (
            item.map(|reg| reg.owner.clone()).unwrap_or_default(),
            OwnedObjectPath::try_from(item.map(|reg| reg.path.as_str()).unwrap_or("/")).unwrap(),
        )
    }
    async fn get_menus(&self) -> Vec<(u32, String, OwnedObjectPath)> {
        let state = self.0.state.lock().await;
        state
            .registrations
            .iter()
            .filter_map(|(id, reg)| {
                OwnedObjectPath::try_from(reg.path.as_str())
                    .ok()
                    .map(|path| (*id, reg.owner.clone(), path))
            })
            .collect()
    }
}
#[interface(name = "org.lumendesktop.GlobalMenuPrototype")]
impl Ui {
    async fn state(&self) -> String {
        self.0.state.lock().await.snapshot.to_string()
    }
    async fn open(&self, token: String, id: i32, #[zbus(connection)] conn: &Connection) -> bool {
        self.0.open(conn, &token, id).await
    }
    async fn activate(
        &self,
        token: String,
        id: i32,
        #[zbus(connection)] conn: &Connection,
    ) -> bool {
        self.0.activate(conn, &token, id, None).await
    }
}
