//! Requests on the GTK-owned default queue. The Rust scanner supplies the ABI
//! metadata and opcodes from the pinned input-method-v2 protocol.
use super::{CStr, Proxy, c_void, events, null_mut, protocol};
use protocol::{
    __interfaces::{
        ZWP_INPUT_METHOD_KEYBOARD_GRAB_V2_INTERFACE, ZWP_INPUT_METHOD_MANAGER_V2_INTERFACE,
        ZWP_INPUT_METHOD_V2_INTERFACE, ZWP_INPUT_POPUP_SURFACE_V2_INTERFACE,
    },
    zwp_input_method_manager_v2 as manager, zwp_input_method_v2 as method,
};
use wayland_backend::protocol::{Interface, wl_argument as Arg, wl_interface, wl_message};
use wayland_client::protocol::{
    __interfaces::{WL_REGISTRY_INTERFACE, WL_SEAT_INTERFACE},
    wl_display, wl_registry,
};
pub type Dispatcher =
    unsafe extern "C" fn(*const c_void, Proxy, u32, *const wl_message, *const Arg) -> i32;

#[link(name = "wayland-client")]
unsafe extern "C" {
    fn wl_proxy_marshal_array_flags(
        proxy: Proxy,
        opcode: u32,
        interface: *const wl_interface,
        version: u32,
        flags: u32,
        args: *mut Arg,
    ) -> Proxy;
    fn wl_proxy_add_dispatcher(
        proxy: Proxy,
        dispatch: Dispatcher,
        implementation: Proxy,
        data: Proxy,
    ) -> i32;
    fn wl_display_roundtrip(display: Proxy) -> i32;
    fn wl_display_flush(display: Proxy) -> i32;
    fn wl_proxy_destroy(proxy: Proxy);
}
pub fn flush(display: Proxy) {
    if !display.is_null() {
        // SAFETY: display belongs to GDK for the lifetime of the bridge.
        unsafe {
            wl_display_flush(display);
        }
    }
}
pub fn roundtrip(display: Proxy) -> bool {
    // SAFETY: no bridge state is borrowed while GTK dispatches events.
    unsafe { wl_display_roundtrip(display) >= 0 }
}
fn new(
    parent: Proxy,
    op: u16,
    kind: &Interface,
    args: &mut [Arg],
    dispatch: Option<Dispatcher>,
) -> Proxy {
    let Some(interface) = kind.c_ptr else {
        return null_mut();
    };
    if parent.is_null() {
        return null_mut();
    }
    // SAFETY: callers supply the XML-defined arguments in wire order. Each
    // listener has static lifetime and is registered before the first dispatch.
    unsafe {
        let proxy =
            wl_proxy_marshal_array_flags(parent, op.into(), interface, 1, 0, args.as_mut_ptr());
        if let Some(handler) = dispatch
            && !proxy.is_null()
            && wl_proxy_add_dispatcher(proxy, handler, null_mut(), null_mut()) != 0
        {
            wl_proxy_destroy(proxy);
            return null_mut();
        }
        proxy
    }
}
fn id() -> Arg {
    Arg {
        o: std::ptr::null(),
    }
}
pub fn registry(display: Proxy) -> Proxy {
    new(
        display,
        wl_display::REQ_GET_REGISTRY_OPCODE,
        &WL_REGISTRY_INTERFACE,
        &mut [id()],
        Some(events::registry),
    )
}
pub fn bind(registry: Proxy, name: u32, seat: bool) -> Proxy {
    let kind = if seat {
        &WL_SEAT_INTERFACE
    } else {
        &ZWP_INPUT_METHOD_MANAGER_V2_INTERFACE
    };
    let Some(info) = kind.c_ptr else {
        return null_mut();
    };
    new(
        registry,
        wl_registry::REQ_BIND_OPCODE,
        kind,
        &mut [Arg { u: name }, Arg { s: info.name }, Arg { u: 1 }, id()],
        None,
    )
}
pub fn method(manager: Proxy, seat: Proxy) -> Proxy {
    new(
        manager,
        manager::REQ_GET_INPUT_METHOD_OPCODE,
        &ZWP_INPUT_METHOD_V2_INTERFACE,
        &mut [Arg { o: seat }, id()],
        Some(events::method),
    )
}
pub fn popup(method: Proxy, surface: Proxy) -> Proxy {
    new(
        method,
        method::REQ_GET_INPUT_POPUP_SURFACE_OPCODE,
        &ZWP_INPUT_POPUP_SURFACE_V2_INTERFACE,
        &mut [id(), Arg { o: surface }],
        Some(events::popup),
    )
}
pub fn keyboard(method: Proxy) -> Proxy {
    new(
        method,
        method::REQ_GRAB_KEYBOARD_OPCODE,
        &ZWP_INPUT_METHOD_KEYBOARD_GRAB_V2_INTERFACE,
        &mut [id()],
        Some(events::keyboard),
    )
}
fn send(proxy: Proxy, op: u16, destroy: bool, args: &mut [Arg]) {
    // SAFETY: non-constructors have no result interface. A destructor consumes
    // its proxy and the caller clears it from the live state.
    unsafe {
        wl_proxy_marshal_array_flags(
            proxy,
            op.into(),
            std::ptr::null(),
            1,
            destroy.into(),
            args.as_mut_ptr(),
        );
    }
}
pub fn release(grab: Proxy, popup: Proxy) {
    if !grab.is_null() {
        send(
            grab,
            protocol::zwp_input_method_keyboard_grab_v2::REQ_RELEASE_OPCODE,
            true,
            &mut [],
        );
    }
    if !popup.is_null() {
        send(
            popup,
            protocol::zwp_input_popup_surface_v2::REQ_DESTROY_OPCODE,
            true,
            &mut [],
        );
    }
}
pub fn commit(method: Proxy, text: &CStr, serial: u32, delete: Option<u32>) {
    if let Some(before) = delete {
        send(
            method,
            method::REQ_DELETE_SURROUNDING_TEXT_OPCODE,
            false,
            &mut [Arg { u: before }, Arg { u: 0 }],
        );
    }
    send(
        method,
        method::REQ_COMMIT_STRING_OPCODE,
        false,
        &mut [Arg { s: text.as_ptr() }],
    );
    send(
        method,
        method::REQ_COMMIT_OPCODE,
        false,
        &mut [Arg { u: serial }],
    );
}
