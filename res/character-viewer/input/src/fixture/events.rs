use super::{
    Connection, Dispatch, Handle, Manager, State, WEnum, delegate_noop, grab, method, wl_keyboard,
    wl_registry, wl_seat,
};
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore Manager);

// Only registry events need the proxy and queue to bind newly discovered globals.
trait InputEvent: wayland_client::Proxy {
    fn apply(&self, state: &mut State, event: Self::Event, queue: &Handle);
}

impl<I: InputEvent> Dispatch<I, ()> for State {
    fn event(s: &mut Self, proxy: &I, event: I::Event, _: &(), _: &Connection, queue: &Handle) {
        proxy.apply(s, event, queue);
    }
}

impl InputEvent for wl_registry::WlRegistry {
    fn apply(&self, s: &mut State, event: wl_registry::Event, q: &Handle) {
        let wl_registry::Event::Global {
            name, interface, ..
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_seat" if s.seat.is_none() => s.seat = Some(self.bind(name, 1, q, ())),
            "zwp_input_method_manager_v2" => s.manager = Some(self.bind(name, 1, q, ())),
            _ => (),
        }
    }
}
impl InputEvent for method::ZwpInputMethodV2 {
    fn apply(&self, s: &mut State, event: method::Event, _: &Handle) {
        match event {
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
impl InputEvent for grab::ZwpInputMethodKeyboardGrabV2 {
    fn apply(&self, s: &mut State, event: grab::Event, _: &Handle) {
        let grab::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = event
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
