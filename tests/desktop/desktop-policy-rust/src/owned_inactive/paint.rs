use super::pixels::*;
use super::*;
#[derive(Clone, Copy)]
struct Surface<'a> {
    ctx: &'a Context,
    capture: &'a Path,
    row: &'a Value,
    kind: &'a str,
    origin: (i64, i64),
}
impl Surface<'_> {
    fn primary(self, receipt: &mut Vec<Value>) -> Result<()> {
        let Self {
            ctx,
            capture,
            row,
            kind,
            ..
        } = self;
        let primary = &row["primary"];
        need(
            !primary.is_null(),
            format!("Production {kind} primary text missing"),
        )?;
        let text_pixels = matching_pixels(
            ctx,
            capture,
            &primary["rect"],
            self.origin,
            primary["color"]
                .as_str()
                .ok_or("Primary text color missing")?,
        )?;
        need(
            text_pixels >= 4,
            format!("Production {kind} primary text not painted: {text_pixels} pixels"),
        )?;
        receipt.push(
            json!({"kind":kind,"utility":row["utility"],"surface":"readable-primary-text",
            "matchingPixels":text_pixels,"minimumPixels":4}),
        );
        Ok(())
    }
    fn native_button(self, receipt: &mut Vec<Value>, node: &Value) -> Result<()> {
        let Self {
            ctx,
            capture,
            row,
            kind,
            ..
        } = self;
        let deco = &node["deco_rect"];
        let x = number(&deco["x"])? + 20;
        let y = number(&deco["y"])? + 16;
        let expected = if row["active"] == true {
            [255, 95, 87]
        } else {
            [140, 140, 145]
        };
        let actual = pixel(ctx, capture, x, y)?;
        need(
            expected
                .iter()
                .zip(actual)
                .all(|(left, right)| (*left - right).abs() <= 2),
            format!("Painted {kind} native close mismatch at {x},{y}: {expected:?} {actual:?}"),
        )?;
        receipt.push(
            json!({"kind":kind,"utility":row["utility"],"surface":"native-close",
                "point":[x,y],"expected":expected,"actual":actual}),
        );
        Ok(())
    }
    fn owned_buttons(self, receipt: &mut Vec<Value>) -> Result<()> {
        let Self {
            ctx,
            capture,
            row,
            kind,
            ..
        } = self;
        for button in row["controls"].as_array().ok_or("Missing controls")? {
            if button["enabled"] != true {
                continue;
            }
            let bounds = &button["rect"];
            let x = self.origin.0 + bounds["x"].as_f64().unwrap_or(0.0).round() as i64 + 2;
            let y = self.origin.1
                + (bounds["y"].as_f64().unwrap_or(0.0)
                    + bounds["height"].as_f64().unwrap_or(0.0) / 2.0)
                    .round() as i64;
            let expected = rgb(button["color"].as_str().ok_or("No control color")?)?;
            let actual = pixel(ctx, capture, x, y)?;
            need(
                expected
                    .iter()
                    .zip(actual)
                    .all(|(left, right)| (*left - right).abs() <= 2),
                format!(
                    "Painted {kind} owned control mismatch at {x},{y}: {expected:?} {actual:?}"
                ),
            )?;
            receipt.push(
                json!({"kind":kind,"utility":row["utility"],"surface":"owned-control",
                    "point":[x,y],"expected":expected,"actual":actual}),
            );
        }
        Ok(())
    }
    fn selection(self, receipt: &mut Vec<Value>) -> Result<()> {
        let Self {
            ctx,
            capture,
            row,
            kind,
            ..
        } = self;
        if !row["selectionRect"].is_null() {
            let bounds = &row["selectionRect"];
            let x = self.origin.0
                + (bounds["x"].as_f64().unwrap_or(0.0) + bounds["width"].as_f64().unwrap_or(0.0)
                    - 8.0)
                    .round() as i64;
            let y = self.origin.1
                + (bounds["y"].as_f64().unwrap_or(0.0)
                    + bounds["height"].as_f64().unwrap_or(0.0) / 2.0)
                    .round() as i64;
            let expected = rgb(row["selectionFill"].as_str().ok_or("No selection color")?)?;
            let actual = pixel(ctx, capture, x, y)?;
            need(
                expected
                    .iter()
                    .zip(actual)
                    .all(|(left, right)| (*left - right).abs() <= 2),
                format!("Painted {kind} selection mismatch at {x},{y}: {expected:?} {actual:?}"),
            )?;
            receipt.push(
                json!({"kind":kind,"utility":row["utility"],"surface":"selection",
                "point":[x,y],"expected":expected,"actual":actual}),
            );
        }
        Ok(())
    }
}
pub(super) fn painted(
    ctx: &Context,
    capture: &Path,
    snapshots: &[Value; 4],
    clients: &BTreeMap<&str, usize>,
    native: bool,
) -> Result<Vec<Value>> {
    let tree = ctx.tree()?;
    let mut receipt = Vec::new();
    for row in snapshots {
        let kind = row["kind"].as_str().ok_or("Missing owned kind")?;
        let pid = ctx.children[clients[kind]].0.id();
        let title = row["title"].as_str().ok_or("Missing owned title")?;
        let node = find_node(&tree, |item| item["pid"] == pid && item["name"] == title)
            .ok_or_else(|| fail(format!("Native painted owner missing: {kind} {title}")))?;
        let origin_x = number(&node["rect"]["x"])? + number(&node["window_rect"]["x"])?;
        let origin_y = number(&node["rect"]["y"])? + number(&node["window_rect"]["y"])?;
        let surface = Surface {
            ctx,
            capture,
            row,
            kind,
            origin: (origin_x, origin_y),
        };
        surface.primary(&mut receipt)?;
        if native {
            surface.native_button(&mut receipt, &node)?;
        } else {
            surface.owned_buttons(&mut receipt)?;
        }
        surface.selection(&mut receipt)?;
    }
    Ok(receipt)
}
