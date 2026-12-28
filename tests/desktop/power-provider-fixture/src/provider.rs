use super::*;

#[derive(Clone)]
struct Case(Arc<Mutex<String>>);
impl Case {
    fn get(&self) -> String {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, value: &str) {
        *self.0.lock().unwrap() = value.into();
    }
    fn facts(&self) -> (u32, f64) {
        match self.get().as_str() {
            "charging" => (1, 42.),
            "discharging" | "owner-loss" => (2, 42.),
            "low" => (2, 9.),
            "charged" => (4, 100.),
            "empty" => (3, 0.),
            "absent" => (0, 0.),
            "invalid" => (2, 200.),
            _ => (0, 0.),
        }
    }
}
struct Root;
#[interface(name = "org.freedesktop.UPower")]
impl Root {
    fn get_display_device(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(DEVICE).unwrap()
    }
}
struct Control(Case);
#[interface(name = "org.lumen.TestPower")]
impl Control {
    fn set_case(&self, value: &str) {
        self.0.set(value);
    }
}
struct Device(Case);
#[interface(name = "org.freedesktop.UPower.Device")]
impl Device {
    #[zbus(property, name = "IsPresent")]
    fn is_present(&self) -> bool {
        self.0.get() != "absent"
    }
    #[zbus(property, name = "PowerSupply")]
    fn power_supply(&self) -> bool {
        true
    }
    #[zbus(property, name = "Type")]
    fn kind(&self) -> u32 {
        2
    }
    #[zbus(property, name = "Percentage")]
    async fn percentage(&self, #[zbus(connection)] conn: &Connection) -> f64 {
        if self.0.get() == "owner-loss" {
            let _ = conn.release_name(NAME).await;
        }
        self.0.facts().1
    }
    #[zbus(property, name = "State")]
    fn state(&self) -> u32 {
        self.0.facts().0
    }
    #[zbus(property, name = "TimeToEmpty")]
    fn time_to_empty(&self) -> i64 {
        5400
    }
    #[zbus(property, name = "TimeToFull")]
    fn time_to_full(&self) -> i64 {
        1200
    }
}
pub(super) async fn serve() -> Result<()> {
    let case = Case(Arc::new(Mutex::new("discharging".into())));
    let _conn = zbus::connection::Builder::system()?
        .name(NAME)?
        .serve_at(ROOT, Root)?
        .serve_at(ROOT, Control(case.clone()))?
        .serve_at(DEVICE, Device(case))?
        .build()
        .await?;
    println!("READY");
    std::future::pending::<()>().await;
    Ok(())
}
