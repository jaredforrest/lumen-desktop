// Shared control surface for the calendar and Settings text-size fixtures.
// The per-fixture root supplies Options, the shell title and control label.
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[path = "../controls/asset_tree.rs"]
mod asset_tree;
#[path = "../controls/helpers.rs"]
mod helpers;
#[path = "../controls/runtime.rs"]
mod runtime;
use asset_tree::copy_tree;
use helpers::{fail, number, pause, read_json, require, save_json};
use runtime::{first_file, launcher_environment, resolve_command, wait};
use support::find_node;
#[path = "../controls/window.rs"]
mod driver;
#[path = "../controls/keyboard.rs"]
mod keyboard;
#[path = "../controls/tree.rs"]
mod support;
use driver::Driver;
struct Managed(Child);
