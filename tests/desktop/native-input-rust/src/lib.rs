//! Shared private Wayland session and RGB evidence helpers for display fixtures.
include!("../../fixture-support/display/common.rs");
#[path = "../../fixture-support/display/raster.rs"]
mod raster;
mod session;
pub use raster::Raster;
pub use session::Session;
