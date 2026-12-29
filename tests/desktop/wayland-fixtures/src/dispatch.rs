use super::*;
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &Handle,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = e
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => s.compositor = Some(r.bind(name, version.min(4), q, ())),
            "wl_shm" => s.shm = Some(r.bind(name, 1, q, ())),
            "xdg_wm_base" => s.wm = Some(r.bind(name, 1, q, ())),
            "wl_seat" => {
                let _: wl_seat::WlSeat = r.bind(
                    name,
                    version.min(if s.relationships { 5 } else { 1 }),
                    q,
                    (),
                );
            }
            "zwp_pointer_constraints_v1" if !s.relationships => {
                s.constraints = Some(r.bind(name, 1, q, ()))
            }
            "xdg_wm_dialog_v1" if s.relationships => s.dialogs = Some(r.bind(name, 1, q, ())),
            _ => (),
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        s: &mut Self,
        seat: &wl_seat::WlSeat,
        e: wl_seat::Event,
        _: &(),
        _: &Connection,
        q: &Handle,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = e
        else {
            return;
        };
        if s.relationships && s.keyboard.is_none() && caps.contains(wl_seat::Capability::Keyboard) {
            s.keyboard = Some(seat.get_keyboard(q, ()));
        }
        if !s.relationships && s.pointer.is_none() && caps.contains(wl_seat::Capability::Pointer) {
            s.pointer = Some(seat.get_pointer(q, ()));
        }
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        wm: &xdg_wm_base::XdgWmBase,
        e: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = e {
            wm.pong(serial);
        }
    }
}
impl Dispatch<xdg_surface::XdgSurface, usize> for State {
    fn event(
        s: &mut Self,
        xdg: &xdg_surface::XdgSurface,
        e: xdg_surface::Event,
        id: &usize,
        _: &Connection,
        _: &Handle,
    ) {
        if let xdg_surface::Event::Configure { serial } = e {
            let Ok(row) = s.window(*id) else { return };
            if row.xdg != *xdg {
                return;
            }
            xdg.ack_configure(serial);
            let (w, h, ..) = s.geometry();
            row.surface.attach(s.buffer.as_ref(), 0, 0);
            row.surface.damage(0, 0, w, h);
            row.surface.commit();
            if s.relationships {
                println!("mapped {id}");
            } else {
                println!("mapped");
            }
        }
    }
}
delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore xdg_toplevel::XdgToplevel);
delegate_noop!(State: ignore xdg_wm_dialog_v1::XdgWmDialogV1);
delegate_noop!(State: ignore xdg_dialog_v1::XdgDialogV1);
delegate_noop!(State: ignore constraints::ZwpPointerConstraintsV1);
