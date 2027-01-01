use super::*;

impl FixtureEvent<()> for wl_registry::WlRegistry {
    fn apply(
        state: &mut State,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()))
                }
                "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                "ext_session_lock_manager_v1" => {
                    state.manager = Some(registry.bind(name, 1, qh, ()))
                }
                "wl_output" => {
                    if state.outputs.len() >= 4 {
                        state.failed = Some("Output bound".into());
                    } else {
                        state
                            .outputs
                            .push(registry.bind(name, version.min(4), qh, ()));
                    }
                }
                "wl_seat" => {
                    let _: wl_seat::WlSeat = registry.bind(name, version.min(8), qh, ());
                }
                _ => {}
            }
        }
    }
}
impl FixtureEvent<()> for wl_seat::WlSeat {
    fn apply(
        state: &mut State,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
        }
    }
}
impl FixtureEvent<()> for wl_pointer::WlPointer {
    fn apply(
        _: &mut State,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &QueueHandle<State>,
    ) {
        if let wl_pointer::Event::Button {
            serial,
            time,
            button,
            state,
        } = event
        {
            println!(
                "{}",
                json!({"pointer":true,"serial":serial,"time":time,"button":button,
                        "pressed":matches!(state,WEnum::Value(wl_pointer::ButtonState::Pressed))})
            );
            let _ = std::io::stdout().flush();
        }
    }
}
impl FixtureEvent<()> for ext_session_lock_v1::ExtSessionLockV1 {
    fn apply(
        state: &mut State,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &QueueHandle<State>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => {
                state.locked = true;
                println!("{}", json!({"locked":true}));
                let _ = std::io::stdout().flush();
            }
            ext_session_lock_v1::Event::Finished => {
                state.failed = Some("Lock request unavailable".into())
            }
            _ => {}
        }
    }
}
impl FixtureEvent<usize> for ext_session_lock_surface_v1::ExtSessionLockSurfaceV1 {
    fn apply(
        state: &mut State,
        surface: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        index: &usize,
        qh: &QueueHandle<State>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            surface.ack_configure(serial);
            if let Err(error) = state.paint(*index, width, height, qh) {
                state.failed = Some(error.to_string());
            }
        }
    }
}
delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: ignore wl_output::WlOutput);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore ext_session_lock_manager_v1::ExtSessionLockManagerV1);
