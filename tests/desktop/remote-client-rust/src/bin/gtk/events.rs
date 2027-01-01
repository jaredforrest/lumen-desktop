use super::*;
const COLORS: [[u8; 3]; 4] = [
    [0xd0, 0x40, 0x40],
    [0x40, 0xc0, 0x80],
    [0x40, 0x70, 0xd0],
    [0xe0, 0xb0, 0x40],
];
#[derive(Default)]
pub(super) struct State {
    text: String,
    keys: Vec<Value>,
}
pub(super) struct Target(pub(super) Arc<Mutex<State>>);
#[zbus::interface(name = "org.lumen.RemoteTarget")]
impl Target {
    fn status(&self) -> String {
        let state = self.0.lock().unwrap();
        json!({"pid":std::process::id(),"text":state.text,"keys":state.keys,
                "colors":["#d04040","#40c080","#4070d0","#e0b040"]}).to_string()
    }
}
pub(super) unsafe extern "C" fn draw(_: *mut c_void, cr: *mut c_void, index: *mut c_void) -> c_int {
    let color = COLORS[index as usize];
    // SAFETY: GTK lends its Cairo context for this draw emission. The canvas
    // index comes from the four drawing areas registered in create_window.
    unsafe {
        cairo_set_source_rgb(
            cr,
            color[0] as f64 / 255.,
            color[1] as f64 / 255.,
            color[2] as f64 / 255.,
        );
        cairo_paint(cr);
    }
    0
}
pub(super) unsafe extern "C" fn changed(entry: *mut c_void, state: *mut c_void) {
    // SAFETY: This signal belongs to a GtkEntry. Copy its borrowed NUL-terminated
    // text immediately. The boxed Arc lives through gtk_main.
    unsafe {
        let shared = &*(state as *const Arc<Mutex<State>>);
        shared.lock().unwrap().text = CStr::from_ptr(gtk_entry_get_text(entry))
            .to_string_lossy()
            .into_owned();
    }
}
pub(super) unsafe extern "C" fn document_changed(buffer: *mut c_void, state: *mut c_void) {
    // SAFETY: GTK 3.24 defines GtkTextIter with five pointers and nine integers.
    // These aligned buffers fit both iterators. The owned UTF-8 text is copied
    // before g_free and the registered Arc remains live through gtk_main.
    unsafe {
        // Opaque, pointer-aligned storage exceeds GtkTextIter on supported 64-bit targets.
        let mut start = [0usize; 16];
        let mut end = [0usize; 16];
        gtk_text_buffer_get_bounds(buffer, start.as_mut_ptr().cast(), end.as_mut_ptr().cast());
        let text = gtk_text_buffer_get_text(buffer, start.as_ptr().cast(), end.as_ptr().cast(), 1);
        let shared = &*(state as *const Arc<Mutex<State>>);
        shared.lock().unwrap().text = CStr::from_ptr(text).to_string_lossy().into_owned();
        g_free(text.cast());
    }
}
#[repr(C)]
pub(super) struct KeyEvent {
    kind: c_int,
    window: *mut c_void,
    send_event: i8,
    time: u32,
    state: u32,
    keyval: u32,
}
pub(super) unsafe extern "C" fn key(
    _: *mut c_void,
    event: *const KeyEvent,
    state: *mut c_void,
) -> c_int {
    // SAFETY: key-press-event lends a GdkEventKey. KeyEvent matches its repr(C)
    // prefix through keyval. The boxed Arc remains live for this emission.
    unsafe {
        let shared = &*(state as *const Arc<Mutex<State>>);
        shared
            .lock()
            .unwrap()
            .keys
            .push(json!({"keyval":(*event).keyval,"state":(*event).state}));
    }
    0
}
pub(super) unsafe extern "C" fn destroy(_: *mut c_void, _: *mut c_void) {
    // SAFETY: The window destroy callback executes on the active GTK loop thread.
    unsafe {
        gtk_main_quit();
    }
}
