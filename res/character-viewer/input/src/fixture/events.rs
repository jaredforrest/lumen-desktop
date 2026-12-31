use super::{
    Connection, Dispatch, Handle, Manager, State, WEnum, delegate_noop, grab, method, wl_keyboard,
    wl_registry, wl_seat,
};
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore Manager);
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
            name, interface, ..
        } = e
        else {
            return;
        };
        match interface.as_str() {
            "wl_seat" if s.seat.is_none() => s.seat = Some(r.bind(name, 1, q, ())),
            "zwp_input_method_manager_v2" => s.manager = Some(r.bind(name, 1, q, ())),
            _ => (),
        }
    }
}
impl Dispatch<method::ZwpInputMethodV2, ()> for State {
    fn event(
        s: &mut Self,
        _: &method::ZwpInputMethodV2,
        e: method::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        match e {
            method::Event::Activate => s.pending = true,
            method::Event::Deactivate => s.pending = false,
            method::Event::Unavailable => s.unavailable = true,
            method::Event::Done => {
                s.serial = s.serial.wrapping_add(1);
                s.active = s.pending;
                println!("state {} {}", s.serial, u8::from(s.active));
            }
            _ => (),
        }
    }
}
impl Dispatch<grab::ZwpInputMethodKeyboardGrabV2, ()> for State {
    fn event(
        s: &mut Self,
        _: &grab::ZwpInputMethodKeyboardGrabV2,
        e: grab::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        let grab::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = e
        else {
            return;
        };
        let Some(method) = &s.method else { return };
        if !s.composing {
            return;
        }
        match key {
            28 | 1 => {
                if key == 28 {
                    method.commit_string("日本語".into());
                }
                method.set_preedit_string(String::new(), 0, 0);
                method.commit(s.serial);
                s.composing = false;
                println!("candidate {}", if key == 28 { "commit" } else { "cancel" });
            }
            103 | 108 | 105 | 106 => println!("candidate arrow {key}"),
            _ => (),
        }
    }
}
