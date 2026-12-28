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
    fn facts(&self) -> (u32, u32) {
        match self.get().as_str() {
            "disconnected" => (30, 4),
            "associating" => (50, 4),
            "acquiring" => (70, 4),
            "unavailable" => (20, 4),
            "none" => (100, 1),
            "portal" => (100, 2),
            "limited" => (100, 3),
            "unknown" => (100, 0),
            _ => (100, 4),
        }
    }
}
struct Root(Case);
#[interface(name = "org.freedesktop.NetworkManager")]
impl Root {
    fn get_device_by_ip_iface(&self, interface: &str) -> OwnedObjectPath {
        assert_eq!(interface, "wlan0");
        OwnedObjectPath::try_from(WIFI).unwrap()
    }
    fn get_devices(&self) -> Vec<OwnedObjectPath> {
        [WIFI, ETHERNET]
            .into_iter()
            .map(|path| OwnedObjectPath::try_from(path).unwrap())
            .collect()
    }
    #[zbus(property, name = "WirelessEnabled")]
    fn wireless_enabled(&self) -> bool {
        self.0.get() != "disabled"
    }
    #[zbus(property, name = "WirelessHardwareEnabled")]
    fn wireless_hardware_enabled(&self) -> bool {
        true
    }
    #[zbus(property, name = "ConnectivityCheckAvailable")]
    fn connectivity_check_available(&self) -> bool {
        true
    }
    #[zbus(property, name = "ConnectivityCheckEnabled")]
    fn connectivity_check_enabled(&self) -> bool {
        self.0.get() != "unchecked"
    }
    #[zbus(property, name = "Connectivity")]
    fn connectivity(&self) -> u32 {
        4
    }
}
struct Device {
    case: Case,
    wifi: bool,
}
#[interface(name = "org.freedesktop.NetworkManager.Device")]
impl Device {
    #[zbus(property, name = "DeviceType")]
    fn device_type(&self) -> u32 {
        if self.wifi { 2 } else { 1 }
    }
    #[zbus(property, name = "Interface")]
    fn network_interface(&self) -> String {
        if self.wifi { "wlan0" } else { "eth0" }.into()
    }
    #[zbus(property, name = "Managed")]
    fn managed(&self) -> bool {
        true
    }
    #[zbus(property, name = "State")]
    fn state(&self) -> u32 {
        if self.wifi { self.case.facts().0 } else { 100 }
    }
    #[zbus(property, name = "Ip4Connectivity")]
    async fn ip4_connectivity(&self, #[zbus(connection)] conn: &Connection) -> u32 {
        if self.wifi && self.case.get() == "owner-loss" {
            let _ = conn.release_name(NAME).await;
        }
        if self.wifi { self.case.facts().1 } else { 4 }
    }
    #[zbus(property, name = "Ip6Connectivity")]
    fn ip6_connectivity(&self) -> u32 {
        if self.wifi { 1 } else { 4 }
    }
}
struct Control(Case);
#[interface(name = "org.lumen.TestConnectivity")]
impl Control {
    fn set_case(&self, value: &str) {
        self.0.set(value);
    }
}
pub(super) async fn serve() -> Result<()> {
    let case = Case(Arc::new(Mutex::new("full".into())));
    let _conn = zbus::connection::Builder::system()?
        .name(NAME)?
        .serve_at(ROOT, Root(case.clone()))?
        .serve_at(ROOT, Control(case.clone()))?
        .serve_at(
            WIFI,
            Device {
                case: case.clone(),
                wifi: true,
            },
        )?
        .serve_at(ETHERNET, Device { case, wifi: false })?
        .build()
        .await?;
    println!("READY");
    std::future::pending::<()>().await;
    Ok(())
}
