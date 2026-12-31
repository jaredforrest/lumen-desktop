use super::*;

impl Native {
    pub(super) fn pointer_click(&mut self, x: f64, y: f64) -> Result<()> {
        ensure(
            !self.keyboard_route_active,
            "Pointer action forbidden during keyboard-only save route",
        )?;
        let reply = self.swaymsg(&[
            "seat",
            "seat0",
            "cursor",
            "set",
            &(x.round() as i64).to_string(),
            &(y.round() as i64).to_string(),
        ])?;
        ensure(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            "Pointer positioning failed",
        )?;
        for operation in ["m 0.5 0.5", "p", "r"] {
            writeln!(
                self.pointer
                    .as_mut()
                    .ok_or("pointer")?
                    .0
                    .stdin
                    .as_mut()
                    .ok_or("pointer stdin")?,
                "{operation}"
            )?;
            self.pointer
                .as_mut()
                .unwrap()
                .0
                .stdin
                .as_mut()
                .unwrap()
                .flush()?;
            thread::sleep(Duration::from_millis(120));
        }
        Ok(())
    }
    pub(super) fn click_expression(
        &mut self,
        expression: &str,
        session: Option<&str>,
        window: Option<&Value>,
    ) -> Result<()> {
        let script = format!(
            "(()=>{{const element={expression};if(!element)return null;const r=element.getBoundingClientRect();return \
                {{x:r.x+r.width/2,y:r.y+r.height/2,width:r.width,height:r.height,innerWidth,innerHeight}};}})()"
        );
        let geometry = if let Some(session) = session {
            self.evaluate_session(&script, session)?
        } else {
            self.evaluate(&script)?
        };
        ensure(
            as_f64(&geometry, "width")? > 0.0 && as_f64(&geometry, "height")? > 0.0,
            "Missing clickable element",
        )?;
        let native = self.native_window(window, "secondary window")?;
        let client = &native["window_rect"];
        let scale = as_f64(client, "width")? / as_f64(&geometry, "innerWidth")?;
        let (x, y) = Self::screen_point(&native, &geometry, scale)?;
        self.pointer_click(x, y)
    }
    pub(super) fn native_window(
        &self,
        window: Option<&Value>,
        missing: &'static str,
    ) -> Result<Value> {
        let native = if let Some(window) = window {
            self.windows()?
                .into_iter()
                .find(|node| node["id"] == window["id"] && node["pid"] == window["pid"])
                .ok_or(missing)?
        } else {
            self.current_main()?
        };
        Ok(native)
    }
    pub(super) fn screen_point(native: &Value, geometry: &Value, scale: f64) -> Result<(f64, f64)> {
        let client = &native["window_rect"];
        let rect = &native["rect"];
        let x = as_f64(rect, "x")? + as_f64(client, "x")? + as_f64(geometry, "x")? * scale;
        let y = as_f64(rect, "y")? + as_f64(client, "y")? + as_f64(client, "height")?
            - as_f64(geometry, "innerHeight")? * scale
            + as_f64(geometry, "y")? * scale;
        Ok((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_account_for_frame_and_scaled_viewport() {
        let window = json!({
            "rect": {"x": 100, "y": 50},
            "window_rect": {"x": 3, "y": 15, "height": 800}
        });
        let element = json!({"x": 20, "y": 30, "innerHeight": 350});
        assert_eq!(
            Native::screen_point(&window, &element, 2.0).unwrap(),
            (143.0, 225.0)
        );
        assert!(Native::screen_point(&window, &json!({}), 2.0).is_err());
    }
}
