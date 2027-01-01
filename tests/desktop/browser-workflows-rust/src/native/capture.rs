use super::*;

impl Native {
    pub(super) fn capture_presented(
        &mut self,
        expression: &str,
        name: &str,
        session: Option<&str>,
        window: Option<&Value>,
    ) -> Result<bool> {
        let script = format!(
            "(()=>{{const element={expression};if(!element)return null;\
            let r=element.getBoundingClientRect();\
            if(!element.childElementCount){{const range=document.createRange();range.selectNodeContents(element);\
            r=range.getBoundingClientRect();\
            }}return {{x:r.x,y:r.y,width:r.width,height:r.height,text:element.innerText,\
            innerWidth,innerHeight,dpr:devicePixelRatio}};}})()"
        );
        let active = session.unwrap_or(&self.session).to_string();
        let info = self.evaluate_session(&script, &active)?;
        if info.is_null() || as_f64(&info, "width")? <= 0.0 || as_f64(&info, "height")? <= 0.0 {
            return Ok(false);
        }
        let native = self.native_window(window, "captured window")?;
        let client = &native["window_rect"];
        let scale = as_f64(client, "width")? / as_f64(&info, "innerWidth")?;
        let stem = name.strip_suffix(".png").unwrap_or(name);
        if (scale - as_f64(&info, "dpr")?).abs() >= 0.000001 {
            save(
                &self.out.join(format!("{stem}-paint.json")),
                &json!({"painted":false,
                        "reason":"Native configure and application viewport have not committed together","content":info,
                        "native":native}),
            )?;
            return Ok(false);
        }
        let Some(reference) = self.viewport_reference(&active, &info, scale)? else {
            return Ok(false);
        };
        self.check_reference(name, stem, &native, &info, scale, &reference)
    }
    pub(super) fn viewport_reference(
        &mut self,
        active: &str,
        info: &Value,
        scale: f64,
    ) -> Result<Option<Image>> {
        let screenshot = self.cdp(
            "Page.captureScreenshot",
            json!({"format":"png","fromSurface":true,"captureBeyondViewport":false}),
            Some(active),
        )?;
        let encoded = screenshot["data"].as_str().ok_or("screenshot data")?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded)?;
        let viewport = Image::from_png(&bytes)?;
        if viewport.width != (as_f64(info, "innerWidth")? * scale).round() as usize
            || viewport.height != (as_f64(info, "innerHeight")? * scale).round() as usize
        {
            return Ok(None);
        }
        let left = (as_f64(info, "x")? * scale).round() as usize;
        let top = (as_f64(info, "y")? * scale).round() as usize;
        let width = (as_f64(info, "width")? * scale).round() as usize;
        let height = (as_f64(info, "height")? * scale).round() as usize;
        let reference = viewport.crop(left, top, width, height)?;
        Ok(Some(reference))
    }
    pub(super) fn check_reference(
        &mut self,
        name: &str,
        stem: &str,
        native: &Value,
        info: &Value,
        scale: f64,
        reference: &Image,
    ) -> Result<bool> {
        reference.save_png(&self.out.join(format!("{stem}-reference.png")))?;
        self.capture(name)?;
        let screen = Image::load_png(&self.out.join(name))?;
        let origin = Self::screen_point(native, info, scale)?;
        let result = match_paint(reference, &screen, origin);
        save(
            &self.out.join(format!("{stem}-paint.json")),
            &json!({"result":result,"content":info,"native":native}),
        )?;
        Ok(result["painted"] == true)
    }
    pub(super) fn wait_capture(
        &mut self,
        expression: &str,
        name: &str,
        session: Option<&str>,
        window: Option<&Value>,
    ) -> Result<()> {
        wait(
            &format!("actual presented application content: {name}"),
            Duration::from_secs(15),
            || {
                Ok(self
                    .capture_presented(expression, name, session, window)?
                    .then_some(()))
            },
        )
    }
}
