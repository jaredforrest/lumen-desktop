//! Optional character viewer bridge on GTK's Wayland display and main thread.
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
    ptr::null_mut,
};
mod events;
mod field;
mod keyboard;
pub mod protocol;
mod repeat;
mod wire;
type Proxy = *mut c_void;
type Change = extern "C" fn();
type Replace = extern "C" fn(*const c_char, u32, u32, u32);
#[derive(Default)]
struct Bridge {
    display: Proxy,
    seat: Proxy,
    manager: Proxy,
    method: Proxy,
    popup: Proxy,
    grab: Proxy,
    window: *mut gtk_sys::GtkWidget,
    available: bool,
    positioned: bool,
    changed: Option<Change>,
    replacement: Option<Replace>,
    field: field::Field,
    keys: keyboard::Keys,
    repeat: repeat::Repeat,
}
thread_local! {static STATE:RefCell<Bridge>=RefCell::new(Bridge::default());}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_wayland_display_get_type() -> usize;
    fn gdk_wayland_display_get_wl_display(display: *mut gdk_sys::GdkDisplay) -> Proxy;
    fn gdk_wayland_window_set_use_custom_surface(window: *mut gdk_sys::GdkWindow);
    fn gdk_wayland_window_get_wl_surface(window: *mut gdk_sys::GdkWindow) -> Proxy;
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_replacement_callback(callback: Replace) {
    STATE.with_borrow_mut(|s| s.replacement = Some(callback));
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_init(changed: Change) -> i32 {
    // SAFETY: the viewer initializes GTK on the thread calling this function.
    let display = unsafe {
        let gd = gdk_sys::gdk_display_get_default();
        if gd.is_null()
            || gobject_sys::g_type_check_instance_is_a(gd.cast(), gdk_wayland_display_get_type())
                == 0
        {
            return 0;
        }
        gdk_wayland_display_get_wl_display(gd)
    };
    if display.is_null() || wire::registry(display).is_null() {
        return 0;
    }
    STATE.with_borrow_mut(|s| {
        s.display = display;
        s.changed = Some(changed);
    });
    if !wire::roundtrip(display) {
        return 0;
    }
    let ready = STATE.with_borrow_mut(|s| {
        if s.seat.is_null() || s.manager.is_null() {
            return false;
        }
        s.method = wire::method(s.manager, s.seat);
        s.available = !s.method.is_null();
        s.available
    });
    if !ready || !wire::roundtrip(display) {
        return 0;
    }
    cv_available()
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_active() -> i32 {
    STATE.with_borrow(|s| i32::from(s.available && s.field.active))
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_available() -> i32 {
    STATE.with_borrow(|s| s.available.into())
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_positioned() -> i32 {
    STATE.with_borrow(|s| s.positioned.into())
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_epoch() -> u32 {
    STATE.with_borrow(|s| s.field.epoch)
}
#[unsafe(no_mangle)]
pub extern "C" fn cv_hide() {
    STATE.with_borrow_mut(|s| {
        s.repeat.stop();
        s.window = null_mut();
        wire::release(std::mem::take(&mut s.grab), std::mem::take(&mut s.popup));
        wire::flush(s.display);
    });
}
/// # Safety
/// The viewer owns this realized GTK widget until cv_hide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cv_attach(widget: *mut gtk_sys::GtkWidget) -> i32 {
    if cv_active() == 0 || widget.is_null() {
        return 0;
    }
    // SAFETY: the caller retains the widget and GTK owns its Wayland surface.
    let surface = unsafe {
        let gd = gtk_sys::gtk_widget_get_window(widget);
        if gd.is_null() {
            return 0;
        }
        gdk_wayland_window_set_use_custom_surface(gd);
        gdk_wayland_window_get_wl_surface(gd)
    };
    if surface.is_null() {
        return 0;
    }
    STATE.with_borrow_mut(|s| {
        if !s.window.is_null() {
            return 0;
        }
        s.positioned = false;
        let popup = wire::popup(s.method, surface);
        if popup.is_null() {
            return 0;
        }
        let grab = wire::keyboard(s.method);
        if grab.is_null() {
            wire::release(grab, popup);
            return 0;
        }
        s.window = widget;
        s.grab = grab;
        s.popup = popup;
        wire::flush(s.display);
        1
    })
}
fn commit(text: &CStr, epoch: u32, replacement: Option<(u32, u32)>) -> i32 {
    STATE.with_borrow(|s| {
        if !s.available || !s.field.active || epoch != s.field.epoch {
            return 0;
        }
        if let Some((before, serial)) = replacement
            && (!s.window.is_null() || !s.field.replace_allowed(before, serial))
        {
            return 0;
        }
        wire::commit(
            s.method,
            text,
            s.field.serial,
            replacement.map(|(before, _)| before),
        );
        wire::flush(s.display);
        1
    })
}
/// # Safety
/// text must be a valid NUL-terminated string for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cv_commit(text: *const c_char, epoch: u32) -> i32 {
    if text.is_null() {
        return 0;
    }
    // SAFETY: borrowed only until the request has been marshalled.
    commit(unsafe { CStr::from_ptr(text) }, epoch, None)
}
/// # Safety
/// text must be a valid NUL-terminated string for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cv_replace(
    before: u32,
    text: *const c_char,
    epoch: u32,
    serial: u32,
) -> i32 {
    if text.is_null() {
        return 0;
    }
    // SAFETY: borrowed only until the request has been marshalled.
    commit(
        unsafe { CStr::from_ptr(text) },
        epoch,
        Some((before, serial)),
    )
}
