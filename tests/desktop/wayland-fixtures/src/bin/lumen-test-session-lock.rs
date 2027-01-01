// A disposable lock for the nested compositor. No credential handling.
use std::io::{self, Read};
use wayland_client::{
    Connection, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1::ExtSessionLockManagerV1 as Manager,
    ext_session_lock_v1::{Event, ExtSessionLockV1 as Lock},
};
struct Driver;
delegate_noop!(Driver: ignore Manager);
impl FixtureEvent<GlobalListContents> for wl_registry::WlRegistry {
    fn apply(
        _: &mut Driver,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &QueueHandle<Driver>,
    ) {
    }
}
impl FixtureEvent<()> for Lock {
    fn apply(_: &mut Driver, _: &Lock, event: Event, _: &(), _: &QueueHandle<Driver>) {
        if let Event::Locked = event {
            println!("locked");
        }
    }
}
fn main() {
    let conn = Connection::connect_to_env().unwrap_or_else(|_| std::process::exit(1));
    let (globals, mut queue) =
        registry_queue_init::<Driver>(&conn).unwrap_or_else(|_| std::process::exit(2));
    let q = queue.handle();
    let manager: Manager = globals
        .bind(&q, 1..=1, ())
        .unwrap_or_else(|_| std::process::exit(2));
    let lock = manager.lock(&q, ());
    if queue.roundtrip(&mut Driver).is_err() {
        return;
    }
    let mut command = [0];
    if io::stdin().read_exact(&mut command).is_ok() && command == [b'u'] {
        lock.unlock_and_destroy();
        let _ = queue.roundtrip(&mut Driver);
    }
}

type ClientState = Driver;
#[path = "../dispatch.rs"]
mod event_dispatch;
use event_dispatch::FixtureEvent;
