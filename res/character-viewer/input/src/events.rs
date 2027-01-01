use super::{CStr, CString, Proxy, STATE, c_void, protocol, repeat, wire};
use protocol::{
    zwp_input_method_keyboard_grab_v2 as grab, zwp_input_method_v2 as im,
    zwp_input_popup_surface_v2 as surface,
};
use wayland_backend::protocol::{wl_argument as Arg, wl_message as Message};
use wayland_client::protocol::wl_registry;

// SAFETY: libwayland calls each dispatcher with the matching XML interface.
// Only access arguments for the specific event, before returning to libwayland.
pub unsafe extern "C" fn registry(
    _: *const c_void,
    object: Proxy,
    op: u32,
    _: *const Message,
    args: *const Arg,
) -> i32 {
    if op != u32::from(wl_registry::EVT_GLOBAL_OPCODE) {
        return 0;
    }
    // SAFETY: wl_registry.global carries a uint then a non-null string valid through this dispatch.
    let (name, interface) = unsafe { ((*args).u, CStr::from_ptr((*args.add(1)).s)) };
    STATE.with_borrow_mut(|s| match interface.to_bytes() {
        b"wl_seat" if s.seat.is_null() => s.seat = wire::bind(object, name, true),
        b"zwp_input_method_manager_v2" if s.manager.is_null() => {
            s.manager = wire::bind(object, name, false)
        }
        _ => (),
    });
    0
}
pub unsafe extern "C" fn popup(
    _: *const c_void,
    object: Proxy,
    op: u32,
    _: *const Message,
    _: *const Arg,
) -> i32 {
    if op == u32::from(surface::EVT_TEXT_INPUT_RECTANGLE_OPCODE) {
        STATE.with_borrow_mut(|s| {
            if object == s.popup {
                s.positioned = true;
            }
        });
    }
    0
}
fn done() {
    let (changed, replacement) = STATE.with_borrow_mut(|s| {
        let (reset, text) = s.field.done(!s.window.is_null());
        let changed = if reset { s.changed } else { None };
        let replacement = text.zip(s.replacement).map(|(text, callback)| {
            (
                text,
                callback,
                s.field.cursor,
                s.field.epoch,
                s.field.serial,
            )
        });
        (changed, replacement)
    });
    // The viewer may call hide or replace synchronously.
    if let Some(callback) = changed {
        callback();
    }
    if let Some((text, callback, cursor, epoch, serial)) = replacement
        && let Ok(value) = CString::new(text)
    {
        callback(value.as_ptr(), cursor, epoch, serial);
    }
}
fn unavailable() {
    let changed = STATE.with_borrow_mut(|s| {
        s.available = false;
        s.field.deactivate();
        s.field.active = false;
        s.changed
    });
    if let Some(callback) = changed {
        callback();
    }
}
pub unsafe extern "C" fn method(
    _: *const c_void,
    _: Proxy,
    op: u32,
    _: *const Message,
    args: *const Arg,
) -> i32 {
    let Ok(code) = u16::try_from(op) else {
        return -1;
    };
    // SAFETY: the method listener receives a string plus two offsets for
    // surrounding text, and unsigned fields for cause and content type.
    unsafe {
        match code {
            im::EVT_DONE_OPCODE => done(),
            im::EVT_UNAVAILABLE_OPCODE => unavailable(),
            im::EVT_ACTIVATE_OPCODE => STATE.with_borrow_mut(|s| s.field.activate()),
            im::EVT_DEACTIVATE_OPCODE => STATE.with_borrow_mut(|s| s.field.deactivate()),
            im::EVT_TEXT_CHANGE_CAUSE_OPCODE => STATE.with_borrow_mut(|s| s.field.cause((*args).u)),
            im::EVT_CONTENT_TYPE_OPCODE => {
                STATE.with_borrow_mut(|s| s.field.content((*args).u, (*args.add(1)).u))
            }
            im::EVT_SURROUNDING_TEXT_OPCODE => {
                let text = CStr::from_ptr((*args).s).to_bytes();
                STATE.with_borrow_mut(|s| {
                    s.field
                        .surrounding(text, (*args.add(1)).u, (*args.add(2)).u)
                });
            }
            _ => return -1,
        }
    }
    0
}
pub unsafe extern "C" fn keyboard(
    _: *const c_void,
    _: Proxy,
    op: u32,
    _: *const Message,
    args: *const Arg,
) -> i32 {
    let Ok(code) = u16::try_from(op) else {
        return -1;
    };
    // SAFETY: all fields are from the corresponding keyboard-grab event.
    unsafe {
        let value = |n| (*args.add(n)).u;
        match code {
            grab::EVT_KEYMAP_OPCODE => {
                use std::os::fd::FromRawFd;
                let file = std::fs::File::from_raw_fd((*args.add(1)).h);
                STATE.with_borrow_mut(|s| s.keys.install(value(0), file, value(2)));
            }
            grab::EVT_KEY_OPCODE => repeat::key(value(2), value(3) == 1, value(1)),
            grab::EVT_MODIFIERS_OPCODE => {
                STATE.with_borrow_mut(|s| s.keys.modifiers(value(1), value(2), value(3), value(4)))
            }
            grab::EVT_REPEAT_INFO_OPCODE => {
                STATE.with_borrow_mut(|s| s.repeat.configure((*args).i, (*args.add(1)).i))
            }
            _ => return -1,
        }
    }
    0
}
