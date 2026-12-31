use super::{Result, Value, capture, swaymsg};
use capture::{capture_identity, capture_window, captured_action, captured_node, layout_hover};
pub(super) fn captured_request(args: &[String]) -> Result<()> {
    if args[0] == "--capture" {
        if args.len() != 3 {
            return Err("Capture requires application and title".into());
        }
        let tree = swaymsg(&["-r", "-t", "get_tree"])?;
        println!("{}", capture_window(&tree, &args[1], &args[2])?);
        return Ok(());
    }
    if args.len() < 3 || args[1].len() > 16384 {
        return Err("Bounded captured request required".into());
    }
    let capture: Value = serde_json::from_str(&args[1]).map_err(|e| e.to_string())?;
    capture_identity(&capture)?;
    if args[2] == "--layout-leave" && args.len() == 3 {
        let payload = serde_json::json!({"lumen_layout":1,"id":0,"capture":capture});
        let reply = swaymsg(&["-t", "send_tick", &payload.to_string()])?;
        if reply["success"] != true {
            return Err("Window menu leave rejected".into());
        }
        return Ok(());
    }
    apply_request(args, capture)
}
fn apply_request(args: &[String], capture: Value) -> Result<()> {
    let tree = swaymsg(&["-r", "-t", "get_tree"])?;
    let node = captured_node(&tree, &capture)?;
    if args[2] == "--action" && args.len() == 4 {
        let reply = swaymsg(&["-r", &captured_action(&capture, &args[3])?])?;
        if !reply
            .as_array()
            .is_some_and(|rows| rows.len() == 1 && rows[0]["success"] == true)
        {
            return Err("Captured window action rejected".into());
        }
    } else if args[2] == "--layout-hover" && args.len() == 5 {
        let x = args[3].parse::<f64>().map_err(|_| "Invalid hover x")?;
        let y = args[4].parse::<f64>().map_err(|_| "Invalid hover y")?;
        let payload = layout_hover(node, &capture, x, y)?;
        let reply = swaymsg(&["-t", "send_tick", &payload.to_string()])?;
        if reply["success"] != true {
            return Err("Window menu hover rejected".into());
        }
    } else {
        return Err("Unknown captured request".into());
    }
    Ok(())
}
