//! A single Wayland callback boundary for the fixture's typed proxy handlers.
//! Proxy implementations supply native event_created_child! mappings when
//! an incoming event creates a new object. A leaf proxy accepts no child opcodes.
use super::ClientState;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

pub(super) trait FixtureEvent<Data>: Proxy {
    fn apply(
        state: &mut ClientState,
        proxy: &Self,
        event: Self::Event,
        data: &Data,
        queue: &QueueHandle<ClientState>,
    );

    wayland_client::event_created_child!(ClientState, Self, []);
}

impl<I, Data> Dispatch<I, Data> for ClientState
where
    I: FixtureEvent<Data>,
    Data: Send + Sync + 'static,
{
    fn event(
        state: &mut Self,
        proxy: &I,
        event: I::Event,
        data: &Data,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        I::apply(state, proxy, event, data, queue);
    }

    fn event_created_child(
        opcode: u16,
        queue: &QueueHandle<ClientState>,
    ) -> std::sync::Arc<dyn wayland_client::backend::ObjectData> {
        I::event_created_child(opcode, queue)
    }
}
