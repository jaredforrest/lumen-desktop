use super::*;

impl FixtureEvent<()> for wl_registry::WlRegistry {
    fn apply(
        state: &mut State,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        qh: &QueueHandle<State>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()))
                }
                "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                "xdg_wm_base" => state.wm = Some(registry.bind(name, version.min(3), qh, ())),
                "xdg_wm_dialog_v1" => state.dialogs = Some(registry.bind(name, 1, qh, ())),
                "wl_output" => {
                    if state.outputs.len() >= 8 || version < 4 {
                        state.error = Some("Output capability/bound unavailable".into());
                    } else {
                        let output = registry.bind(name, 4, qh, name);
                        state.outputs.push((name, output, None));
                    }
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                state.outputs.retain(|(id, _, _)| *id != name)
            }
            _ => {}
        }
    }
}
impl FixtureEvent<u32> for wl_output::WlOutput {
    fn apply(
        state: &mut State,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        id: &u32,
        _: &QueueHandle<State>,
    ) {
        if let wl_output::Event::Name { name } = event {
            if name.len() > 4096 {
                state.error = Some("Output name bound".into());
            } else if let Some(row) = state.outputs.iter_mut().find(|(n, _, _)| n == id) {
                row.2 = Some(name);
            }
        }
    }
}
impl FixtureEvent<()> for xdg_wm_base::XdgWmBase {
    fn apply(
        _: &mut State,
        wm: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &QueueHandle<State>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm.pong(serial);
        }
    }
}
impl FixtureEvent<usize> for xdg_surface::XdgSurface {
    fn apply(
        state: &mut State,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        id: &usize,
        _: &QueueHandle<State>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            if let (Some(row), Some(buffer)) = (state.rows.get(*id), &state.buffer) {
                row.surface.attach(Some(buffer), 0, 0);
                row.surface.damage_buffer(0, 0, 640, 480);
                row.surface.commit();
            }
        }
    }
}
impl FixtureEvent<usize> for xdg_toplevel::XdgToplevel {
    fn apply(
        state: &mut State,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        id: &usize,
        _: &QueueHandle<State>,
    ) {
        if let xdg_toplevel::Event::Configure {
            width,
            height,
            states,
        } = event
        {
            let fullscreen = states.chunks_exact(4).any(|bytes| {
                u32::from_ne_bytes(bytes.try_into().expect("four bytes"))
                    == xdg_toplevel::State::Fullscreen as u32
            });
            if *id == 0 {
                state.fullscreen = fullscreen;
                state.configures = state.configures.saturating_add(1);
            }
            println!(
                "{}",
                json!({"configured":id,"width":width,"height":height,"fullscreen":fullscreen})
            );
        }
    }
}
delegate_noop!(State:ignore wl_compositor::WlCompositor);
delegate_noop!(State:ignore wl_shm::WlShm);
delegate_noop!(State:ignore wl_shm_pool::WlShmPool);
delegate_noop!(State:ignore wl_buffer::WlBuffer);
delegate_noop!(State:ignore wl_surface::WlSurface);
delegate_noop!(State:ignore xdg_wm_dialog_v1::XdgWmDialogV1);
delegate_noop!(State:ignore xdg_dialog_v1::XdgDialogV1);
