//! Read-only translation uses the same raw/translated and consumed-mask paths as
//! the pinned compositor. No text entry, key events, or compositor commands.
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_context_new(flags: u32) -> *mut c_void;
    fn xkb_context_unref(context: *mut c_void);
    #[cfg(test)]
    fn xkb_context_include_path_append(context: *mut c_void, path: *const c_char) -> c_int;
    fn xkb_keymap_new_from_string(
        context: *mut c_void,
        text: *const c_char,
        format: u32,
        flags: u32,
    ) -> *mut c_void;
    fn xkb_keymap_unref(map: *mut c_void);
    fn xkb_keymap_min_keycode(map: *mut c_void) -> u32;
    fn xkb_keymap_max_keycode(map: *mut c_void) -> u32;
    fn xkb_keymap_num_layouts(map: *mut c_void) -> u32;
    fn xkb_keymap_key_get_name(map: *mut c_void, code: u32) -> *const c_char;
    fn xkb_keymap_key_get_syms_by_level(
        map: *mut c_void,
        code: u32,
        layout: u32,
        level: u32,
        symbols: *mut *const u32,
    ) -> c_int;
    fn xkb_state_new(map: *mut c_void) -> *mut c_void;
    fn xkb_state_unref(state: *mut c_void);
    fn xkb_state_update_mask(
        state: *mut c_void,
        depressed: u32,
        latched: u32,
        locked: u32,
        depressed_layout: u32,
        latched_layout: u32,
        locked_layout: u32,
    ) -> u32;
    fn xkb_state_key_get_layout(state: *mut c_void, code: u32) -> u32;
    fn xkb_state_key_get_syms(state: *mut c_void, code: u32, symbols: *mut *const u32) -> c_int;
    fn xkb_state_key_get_consumed_mods2(state: *mut c_void, code: u32, mode: u32) -> u32;
    fn xkb_keysym_to_utf8(symbol: u32, buffer: *mut c_char, size: usize) -> c_int;
    fn xkb_keysym_get_name(symbol: u32, buffer: *mut c_char, size: usize) -> c_int;
    fn xkb_keysym_from_name(name: *const c_char, flags: u32) -> u32;
    #[cfg(test)]
    fn xkb_keymap_get_as_string(map: *mut c_void, format: u32) -> *mut c_char;
}
struct Context(*mut c_void);
impl Drop for Context {
    fn drop(&mut self) {
        if self.0.is_null() { return; }
        // SAFETY: Release the context reference owned by this wrapper exactly once.
        unsafe { xkb_context_unref(self.0) }
    }
}
struct Map(*mut c_void);
impl Drop for Map {
    fn drop(&mut self) {
        if self.0.is_null() { return; }
        // SAFETY: Release the map reference acquired by parse when its owner drops.
        unsafe { xkb_keymap_unref(self.0) }
    }
}
struct State(*mut c_void);
impl Drop for State {
    fn drop(&mut self) {
        if self.0.is_null() { return; }
        // SAFETY: Release the state reference after the final symbol lookup.
        unsafe { xkb_state_unref(self.0) }
    }
}
/// The pair is XKB physical keycode (evdev+8), WLR modifier mask.
pub type Activation = (u16, u8);
#[derive(Default)]
pub struct Model {
    symbols: BTreeMap<(u32, u8), BTreeSet<Activation>>,
    codes: BTreeMap<(u32, u8), BTreeSet<Activation>>,
    names: BTreeMap<u16, String>,
}
fn context() -> Result<Context, String> {
    // Expanded production keymaps must not consult the user's environment or includes.
    // SAFETY: Only the two supported no-defaults flags are supplied, with no pointers.
    let value = Context(unsafe { xkb_context_new(1 | 2) });
    if value.0.is_null() {
        Err("Keyboard context unavailable".into())
    } else {
        Ok(value)
    }
}
fn parse(context: &Context, text: &str) -> Result<Map, String> {
    if text.len() > 128 * 1024 {
        return Err("Keyboard keymap limit exceeded".into());
    }
    let text = CString::new(text).map_err(|_| "Invalid keyboard keymap")?;
    // SAFETY: Context is live and the bounded CString stays valid for parsing.
    let map = Map(unsafe { xkb_keymap_new_from_string(context.0, text.as_ptr(), 1, 0) });
    if map.0.is_null() {
        Err("Keyboard keymap could not be read".into())
    } else {
        Ok(map)
    }
}
/// # Safety
/// The non-null pointer must refer to count symbols from the current XKB query.
unsafe fn syms(pointer: *const u32, count: c_int) -> Vec<u32> {
    if pointer.is_null() || !(0..=8).contains(&count) {
        return vec![];
    }
    // SAFETY: The caller supplies the active XKB array. Copy at most eight words before reuse.
    unsafe { std::slice::from_raw_parts(pointer, count as usize) }.to_vec()
}

mod model;
fn symbol_name(symbol: u32) -> String {
    let mut buffer = [0u8; 128];
    // SAFETY: The buffer is writable for the advertised length including terminator.
    let n = unsafe { xkb_keysym_to_utf8(symbol, buffer.as_mut_ptr().cast(), buffer.len()) };
    if n > 1 && n as usize <= buffer.len() {
        let value = String::from_utf8_lossy(&buffer[..n as usize - 1])
            .to_string();
        if !value.chars().any(char::is_control) {
            return value.to_uppercase();
        }
    }
    // SAFETY: The full array is available for the XKB name and its terminator.
    let n = unsafe { xkb_keysym_get_name(symbol, buffer.as_mut_ptr().cast(), buffer.len()) };
    if n <= 0 || n >= 128 {
        return String::new();
    }
    let value = String::from_utf8_lossy(&buffer[..n as usize])
        .to_string();
    match value.as_str() {
        "Return" => "Enter".into(),
        "Escape" => "Esc".into(),
        "space" => "Space".into(),
        other => other.into(),
    }
}
pub fn symbol(name: &str) -> u32 {
    CString::new(name)
        // SAFETY: CString owns a terminated symbol name through this lookup.
        .map(|s| unsafe { xkb_keysym_from_name(s.as_ptr(), 1) })
        .unwrap_or(0)
}
#[cfg(test)]
pub(crate) mod tests;
