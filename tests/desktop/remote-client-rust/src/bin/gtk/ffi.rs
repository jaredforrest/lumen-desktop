use super::*;
#[link(name = "gtk-3")]
unsafe extern "C" {
    pub(super) fn gtk_init(argc: *mut c_int, argv: *mut *mut *mut c_char);
    pub(super) fn gtk_main();
    pub(super) fn gtk_main_quit();
    pub(super) fn gtk_window_new(kind: c_int) -> *mut c_void;
    pub(super) fn gtk_window_set_title(window: *mut c_void, title: *const c_char);
    pub(super) fn gtk_window_set_default_size(window: *mut c_void, width: c_int, height: c_int);
    pub(super) fn gtk_window_set_decorated(window: *mut c_void, decorated: c_int);
    pub(super) fn gtk_box_new(orientation: c_int, spacing: c_int) -> *mut c_void;
    pub(super) fn gtk_container_add(container: *mut c_void, child: *mut c_void);
    pub(super) fn gtk_box_pack_start(
        container: *mut c_void,
        child: *mut c_void,
        expand: c_int,
        fill: c_int,
        padding: u32,
    );
    pub(super) fn gtk_grid_new() -> *mut c_void;
    pub(super) fn gtk_grid_set_column_homogeneous(grid: *mut c_void, homogeneous: c_int);
    pub(super) fn gtk_grid_set_row_homogeneous(grid: *mut c_void, homogeneous: c_int);
    pub(super) fn gtk_grid_attach(
        grid: *mut c_void,
        child: *mut c_void,
        left: c_int,
        top: c_int,
        width: c_int,
        height: c_int,
    );
    pub(super) fn gtk_drawing_area_new() -> *mut c_void;
    pub(super) fn gtk_entry_new() -> *mut c_void;
    pub(super) fn gtk_text_view_new() -> *mut c_void;
    pub(super) fn gtk_text_view_get_buffer(view: *mut c_void) -> *mut c_void;
    pub(super) fn gtk_text_buffer_get_bounds(
        buffer: *mut c_void,
        start: *mut c_void,
        end: *mut c_void,
    );
    pub(super) fn gtk_text_buffer_get_text(
        buffer: *mut c_void,
        start: *const c_void,
        end: *const c_void,
        hidden: c_int,
    ) -> *mut c_char;
    pub(super) fn gtk_text_buffer_set_text(buffer: *mut c_void, text: *const c_char, length: c_int);
    pub(super) fn gtk_entry_get_text(entry: *mut c_void) -> *const c_char;
    pub(super) fn gtk_entry_set_placeholder_text(entry: *mut c_void, text: *const c_char);
    pub(super) fn gtk_widget_show_all(widget: *mut c_void);
    pub(super) fn gtk_widget_grab_focus(widget: *mut c_void);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    pub(super) fn g_set_prgname(name: *const c_char);
    pub(super) fn g_free(pointer: *mut c_void);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    pub(super) fn g_signal_connect_data(
        instance: *mut c_void,
        signal: *const c_char,
        callback: *const c_void,
        data: *mut c_void,
        destroy: *const c_void,
        flags: u32,
    ) -> u64;
}
#[link(name = "cairo")]
unsafe extern "C" {
    pub(super) fn cairo_set_source_rgb(cr: *mut c_void, r: f64, g: f64, b: f64);
    pub(super) fn cairo_paint(cr: *mut c_void);
}
