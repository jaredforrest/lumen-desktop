use super::{CStr, Proxy, STATE, c_char};
use gdk_sys::{
    GDK_CONTROL_MASK, GDK_KEY_PRESS, GDK_KEY_RELEASE, GDK_MOD1_MASK, GDK_SHIFT_MASK,
    GDK_SUPER_MASK, GdkEvent, gdk_display_get_default, gdk_display_get_default_seat,
    gdk_event_free, gdk_event_new, gdk_event_set_device, gdk_seat_get_keyboard,
};
use std::{fs::File, os::unix::fs::FileExt};

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_context_new(flags: u32) -> Proxy;
    fn xkb_context_unref(context: Proxy);
    fn xkb_keymap_new_from_string(
        context: Proxy,
        value: *const c_char,
        format: u32,
        flags: u32,
    ) -> Proxy;
    fn xkb_keymap_unref(map: Proxy);
    fn xkb_state_new(map: Proxy) -> Proxy;
    fn xkb_state_unref(state: Proxy);
    fn xkb_state_update_mask(
        state: Proxy,
        down: u32,
        latched: u32,
        locked: u32,
        a: u32,
        b: u32,
        group: u32,
    ) -> u32;
    fn xkb_state_mod_name_is_active(state: Proxy, name: *const c_char, component: u32) -> i32;
    fn xkb_state_key_get_one_sym(state: Proxy, key: u32) -> u32;
    fn xkb_state_key_get_layout(state: Proxy, key: u32) -> u32;
    fn xkb_state_key_get_utf8(state: Proxy, key: u32, buffer: *mut c_char, size: usize) -> i32;
    fn xkb_keymap_key_repeats(map: Proxy, key: u32) -> i32;
}
#[derive(Default)]
pub struct Keys {
    map: Proxy,
    state: Proxy,
}
impl Drop for Keys {
    fn drop(&mut self) {
        // SAFETY: both owned handles are installed together after successful allocation.
        unsafe {
            if !self.state.is_null() {
                xkb_state_unref(self.state);
                xkb_keymap_unref(self.map);
            }
        }
    }
}
impl Keys {
    pub fn install(&mut self, format: u32, file: File, size: u32) {
        if format != 1 || !(1..=16 * 1024 * 1024).contains(&size) {
            return;
        }
        let mut bytes = vec![0; size as usize];
        if file.read_exact_at(&mut bytes, 0).is_err() {
            return;
        }
        let Ok(data) = CStr::from_bytes_until_nul(&bytes) else {
            return;
        };
        // SAFETY: XKB parses the terminated buffer synchronously, and the resulting
        // state retains its own reference to the keymap.
        unsafe {
            let context = xkb_context_new(0);
            if context.is_null() {
                return;
            }
            let map = xkb_keymap_new_from_string(context, data.as_ptr(), 1, 0);
            xkb_context_unref(context);
            if map.is_null() {
                return;
            }
            let state = xkb_state_new(map);
            if state.is_null() {
                xkb_keymap_unref(map);
                return;
            }
            *self = Self { map, state };
        }
    }
    pub fn modifiers(&self, down: u32, latched: u32, locked: u32, group: u32) {
        if !self.state.is_null() {
            // SAFETY: the XKB state belongs to this thread and is live until Drop.
            unsafe {
                xkb_state_update_mask(self.state, down, latched, locked, 0, 0, group);
            }
        }
    }
    pub fn repeats(&self, key: u32) -> bool {
        // SAFETY: installed keymaps live for the lifetime of this borrow.
        !self.map.is_null() && unsafe { xkb_keymap_key_repeats(self.map, key + 8) != 0 }
    }
    fn mods(&self) -> u32 {
        let mut flags = 0;
        for (name, flag) in [
            (c"Shift", GDK_SHIFT_MASK),
            (c"Control", GDK_CONTROL_MASK),
            (c"Mod1", GDK_MOD1_MASK),
            (c"Mod4", GDK_SUPER_MASK),
        ] {
            // SAFETY: the caller has checked state, and the modifier names are static.
            if unsafe { xkb_state_mod_name_is_active(self.state, name.as_ptr(), 1 << 3) } > 0 {
                flags |= flag;
            }
        }
        flags
    }
    fn event(
        &self,
        window: *mut gtk_sys::GtkWidget,
        key: u32,
        pressed: bool,
        time: u32,
    ) -> Option<*mut GdkEvent> {
        if window.is_null() || self.state.is_null() {
            return None;
        }
        let code = u16::try_from(key.checked_add(8)?).ok()?;
        let kind = if pressed {
            GDK_KEY_PRESS
        } else {
            GDK_KEY_RELEASE
        };
        // SAFETY: target is realized and retained by the viewer. GDK takes ownership
        // of the copied string and the window reference until gdk_event_free.
        unsafe {
            let gd = gtk_sys::gtk_widget_get_window(window);
            if gd.is_null() {
                return None;
            }
            let event = gdk_event_new(kind);
            if event.is_null() {
                return None;
            }
            let row = &mut (*event).key;
            row.window = gobject_sys::g_object_ref(gd.cast()).cast();
            row.send_event = 1;
            row.time = time;
            row.state = self.mods();
            row.keyval = xkb_state_key_get_one_sym(self.state, code.into());
            row.hardware_keycode = code;
            row.group = xkb_state_key_get_layout(self.state, code.into()) as u8;
            let mut text = [0; 128];
            let n = xkb_state_key_get_utf8(self.state, code.into(), text.as_mut_ptr(), text.len());
            row.string = glib_sys::g_strndup(text.as_ptr(), n.clamp(0, 127) as usize);
            row.length = CStr::from_ptr(row.string).to_bytes().len() as i32;
            let seat = gdk_display_get_default_seat(gdk_display_get_default());
            if !seat.is_null() {
                gdk_event_set_device(event, gdk_seat_get_keyboard(seat));
            }
            Some(event)
        }
    }
}
pub fn dispatch(key: u32, pressed: bool, time: u32) {
    let (window, event) =
        STATE.with_borrow(|s| (s.window, s.keys.event(s.window, key, pressed, time)));
    if let Some(event) = event {
        // SAFETY: dispatch is synchronous and may hide the window. No state borrow
        // spans GTK's event handlers.
        unsafe {
            gtk_sys::gtk_widget_event(window, event);
            gdk_event_free(event);
        }
    }
}
