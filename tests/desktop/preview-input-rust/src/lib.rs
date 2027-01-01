//! Run previews with the same isolated Wayland session as native input tests.
#[path = "../../native-input-rust/src/lib.rs"]
mod native;
pub use native::*;
pub mod keyboard;
