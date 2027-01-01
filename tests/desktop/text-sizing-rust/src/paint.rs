use super::*;

#[path = "../../fixture-support/controls/moments.rs"]
mod moments;
pub(super) fn screenshot_moments(path: &Path, rect: [usize; 4]) -> Result<([f64; 3], [f64; 3])> {
    moments::measure(path, rect, "Invalid input pane crop")
}
pub(super) fn focus_visible(state: &Value) -> Result<bool> {
    let focused = &state["focused"];
    let viewport = &state["viewport"];
    Ok(number(focused, "y")? >= number(viewport, "y")? - 1.
        && number(focused, "y")? + number(focused, "height")?
            <= number(viewport, "y")? + number(viewport, "height")? + 1.)
}
