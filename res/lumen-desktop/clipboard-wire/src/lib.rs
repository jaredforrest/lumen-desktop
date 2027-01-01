//! Bind the first seat on the private data-control queue.
pub use device::ZwlrDataControlDeviceV1 as Device;
pub use offer::ZwlrDataControlOfferV1 as Offer;
pub use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::WlRegistry,
};
pub use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as device,
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 as Manager,
    zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
};

/// Route typed events. Only devices create children, with metadata chosen by the client.
pub trait WireEvent<S>: Proxy {
    type Data;
    fn receive(state: &mut S, event: Self::Event, data: &Self::Data);
    wayland_client::event_created_child!(S, Self, []);
}

pub use WireEvent as LeafEvent;

// These globals are bound once at startup. Neither client changes seats at runtime.
impl<S> WireEvent<S> for WlRegistry {
    type Data = GlobalListContents;
    fn receive(_: &mut S, _: Self::Event, _: &Self::Data) {}
}

pub fn connect<S>(version: u32) -> Result<(EventQueue<S>, Manager, Device), u8>
where
    S: Dispatch<WlRegistry, GlobalListContents>
        + Dispatch<Manager, ()>
        + Dispatch<WlSeat, ()>
        + Dispatch<Device, ()>
        + 'static,
{
    let conn = Connection::connect_to_env().map_err(|_| 1)?;
    let (globals, queue) = registry_queue_init::<S>(&conn).map_err(|_| 2)?;
    let q = queue.handle();
    let manager: Manager = globals.bind(&q, 1..=version, ()).map_err(|_| 2)?;
    let seat: WlSeat = globals.bind(&q, 1..=1, ()).map_err(|_| 2)?;
    let device = manager.get_data_device(&seat, &q, ());
    Ok((queue, manager, device))
}
