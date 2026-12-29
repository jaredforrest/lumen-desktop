// A real private endpoint without data-control globals.
use std::ffi::{CStr, c_char, c_void};
use std::process::ExitCode;

#[link(name = "wayland-server")]
unsafe extern "C" {
    fn wl_display_create() -> *mut c_void;
    fn wl_display_add_socket_auto(display: *mut c_void) -> *const c_char;
    fn wl_display_run(display: *mut c_void);
    fn wl_display_destroy(display: *mut c_void);
}

fn main() -> ExitCode {
    // SAFETY: this thread owns the display until destroy. The name belongs
    // to that display and is consumed before entering the server loop.
    unsafe {
        let display = wl_display_create();
        if display.is_null() {
            return ExitCode::FAILURE;
        }
        let socket = wl_display_add_socket_auto(display);
        if socket.is_null() {
            wl_display_destroy(display);
            return ExitCode::from(2);
        }
        println!("{}", CStr::from_ptr(socket).to_string_lossy());
        wl_display_run(display);
        wl_display_destroy(display);
    }
    ExitCode::SUCCESS
}
