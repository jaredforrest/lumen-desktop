use wayland_client;
use wayland_client::protocol::{wl_keyboard, wl_seat, wl_surface};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3;
pub mod __interfaces {
    use wayland_client::protocol::__interfaces::{
        WL_SEAT_INTERFACE, WL_SURFACE_INTERFACE, wl_seat_interface, wl_surface_interface,
    };
    include!(concat!(env!("OUT_DIR"), "/interfaces.rs"));
}
use self::__interfaces::{
    ZWP_INPUT_METHOD_KEYBOARD_GRAB_V2_INTERFACE, ZWP_INPUT_METHOD_MANAGER_V2_INTERFACE,
    ZWP_INPUT_METHOD_V2_INTERFACE, ZWP_INPUT_POPUP_SURFACE_V2_INTERFACE,
};
include!(concat!(env!("OUT_DIR"), "/client_code.rs"));
