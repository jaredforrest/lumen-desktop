//! Actual GTK framebuffer and editable document in the private remote session.
use serde_json::{Value, json};
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    sync::{Arc, Mutex},
};
#[path = "gtk/ffi.rs"]
mod ffi;
use ffi::*;
#[path = "gtk/events.rs"]
mod events;
use events::*;
unsafe fn create_window(local: bool) -> (*mut c_void, *mut c_void) {
    // SAFETY: The main thread initializes GTK before creating any widgets.
    // Containers retain their children and draw receives only indices 0 through 3.
    unsafe {
        g_set_prgname(if local {
            c"org.lumen.LocalTarget".as_ptr()
        } else {
            c"org.lumen.RemoteTarget".as_ptr()
        });
        gtk_init(std::ptr::null_mut(), std::ptr::null_mut());
        let window = gtk_window_new(0);
        gtk_window_set_title(window, c"Disposable remote target".as_ptr());
        gtk_window_set_default_size(window, 1280, 720);
        gtk_window_set_decorated(window, 0);
        let layout = gtk_box_new(1, 0);
        gtk_container_add(window, layout);
        let grid = gtk_grid_new();
        gtk_grid_set_column_homogeneous(grid, 1);
        gtk_grid_set_row_homogeneous(grid, 1);
        gtk_box_pack_start(layout, grid, 1, 1, 0);
        for index in 0..4 {
            let area = gtk_drawing_area_new();
            g_signal_connect_data(
                area,
                c"draw".as_ptr(),
                draw as *const c_void,
                index as *mut c_void,
                std::ptr::null(),
                0,
            );
            gtk_grid_attach(grid, area, (index % 2) as i32, (index / 2) as i32, 1, 1);
        }
        (window, layout)
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    let local = arguments.iter().any(|argument| argument == "--local");
    let multiline = arguments.iter().any(|argument| argument == "--multiline");
    let seed = arguments
        .windows(2)
        .find(|pair| pair[0] == "--seed-file")
        .map(|pair| std::fs::read_to_string(&pair[1]))
        .transpose()?;
    let shared = Arc::new(Mutex::new(State::default()));
    let _bus = zbus::blocking::connection::Builder::session()?
        .name(if local {
            "org.lumen.LocalTarget"
        } else {
            "org.lumen.RemoteTarget"
        })?
        .serve_at("/Target", Target(shared.clone()))?
        .build()?;
    // SAFETY: The main thread owns the GTK loop. Both key and change callbacks
    // borrow the same boxed Arc until destroy quits the loop. Only then do we
    // recover and drop the Box, without running another dispatch iteration.
    unsafe {
        let (window, layout) = create_window(local);
        let (entry, data) = create_entry(layout, multiline, shared, seed)?;
        g_signal_connect_data(
            entry,
            c"key-press-event".as_ptr(),
            key as *const c_void,
            data,
            std::ptr::null(),
            0,
        );
        g_signal_connect_data(
            window,
            c"destroy".as_ptr(),
            destroy as *const c_void,
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
        );
        gtk_widget_show_all(window);
        gtk_widget_grab_focus(entry);
        gtk_main();
        drop(Box::from_raw(data as *mut Arc<Mutex<State>>));
    }
    Ok(())
}
unsafe fn create_entry(
    layout: *mut c_void,
    multiline: bool,
    shared: Arc<Mutex<State>>,
    seed: Option<String>,
) -> Result<(*mut c_void, *mut c_void), Box<dyn std::error::Error>> {
    // SAFETY: layout is the live GtkBox from create_window. The changed signal
    // uses the entry callback for GtkEntry and the buffer callback for GtkTextView.
    // GTK copies seed bytes synchronously, keeping no pointer to the CString.
    unsafe {
        let entry = if multiline {
            gtk_text_view_new()
        } else {
            gtk_entry_new()
        };
        if !multiline {
            gtk_entry_set_placeholder_text(entry, c"Synthetic remote input".as_ptr());
        }
        gtk_box_pack_start(layout, entry, 0, 0, 0);
        let data = Box::into_raw(Box::new(shared)).cast();
        g_signal_connect_data(
            if multiline {
                gtk_text_view_get_buffer(entry)
            } else {
                entry
            },
            c"changed".as_ptr(),
            if multiline {
                document_changed as *const c_void
            } else {
                changed as *const c_void
            },
            data,
            std::ptr::null(),
            0,
        );
        if let Some(seed) = seed {
            if !multiline {
                return Err("Seeded documents require the multiline fixture".into());
            }
            let seed = std::ffi::CString::new(seed)?;
            gtk_text_buffer_set_text(
                gtk_text_view_get_buffer(entry),
                seed.as_ptr(),
                seed.as_bytes().len().try_into()?,
            );
        }
        Ok((entry, data))
    }
}
