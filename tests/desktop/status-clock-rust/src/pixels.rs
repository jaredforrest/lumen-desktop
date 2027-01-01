use super::*;
#[path = "../../fixture-support/controls/moments.rs"]
mod moments;
pub(super) fn screenshot_moments(path: &Path, rect: [usize; 4]) -> Result<([f64; 3], [f64; 3])> {
    moments::measure(path, rect, "Invalid status crop")
}
