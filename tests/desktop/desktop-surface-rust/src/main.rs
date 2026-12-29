//! Private desktop file surface and native drag acceptance.
mod drag;
mod files;
mod files_copy_undo;
mod files_drag;
mod harness;
#[path = "../../file_transfer_portal.rs"]
mod portal;

use harness::{Options, Result, private_session};

fn main() -> Result<()> {
    let options = Options::parse()?;
    if !options.inside {
        return private_session();
    }
    let _portal = if options.scenario == "drag" || options.scenario.starts_with("files-drag") {
        if std::env::var("LUMEN_PRIVATE_SURFACE_ROOT")? != std::env::var("XDG_RUNTIME_DIR")? {
            return Err("File transfers require the private fixture session".into());
        }
        Some(portal::serve(&std::env::var("DBUS_SESSION_BUS_ADDRESS")?)?)
    } else {
        None
    };
    match options.scenario.as_str() {
        "files" => files::run(options),
        "drag" => drag::run(options),
        "files-drag" | "files-drag-gtk" | "files-drag-copy-undo" => files_drag::run(options),
        _ => Err("Unknown desktop surface scenario".into()),
    }
}
