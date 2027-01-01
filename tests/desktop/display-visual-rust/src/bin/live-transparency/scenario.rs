use super::*;
pub(super) struct Case<'a> {
    pub f: &'a mut Session,
    pub pointer: usize,
    pub qml: &'a Path,
    pub output_rect: &'a Value,
    pub appearance: &'a Path,
    pub palette: &'a Value,
}
impl Case<'_> {
    pub(super) fn run(&mut self, name: &str, mode: &str) -> Result<Value> {
        let initial = self.open(name, mode)?;
        let f = &mut *self.f;
        let pointer = self.pointer;
        let qml = self.qml;
        let output_rect = self.output_rect;
        let native_before = if let Some(t) = title(name) {
            Some(wait("native surface", 12, || native(&f, t))?)
        } else {
            None
        };
        let identifier = native_before.as_ref().map(|n| n["id"].clone());
        let point = point(name, &initial)?;
        move_pointer(f, pointer, point.0, point.1)?;
        pointer_event(f, pointer, "p")?;
        let before = state(&f, &qml, &output_rect)?;

        let frames = self.frames(name, mode, &before, &native_before, &identifier)?;
        let f = &mut *self.f;
        pointer_event(f, pointer, "r")?;
        let after = state(&f, &qml, &output_rect)?;
        check_pointer_action(name, &after)?;
        check_keyboard_action(f, &qml, &output_rect, name)?;
        return Ok(
            json!({"surface":name,"mode":mode,"nativeId":identifier,"frames":frames,"after":after,
                    "afterKeyboard":state(&f,&qml,&output_rect)?}),
        );
    }
    fn open(&self, name: &str, mode: &str) -> Result<Value> {
        let Self {
            f,
            qml,
            output_rect,
            appearance,
            palette,
            ..
        } = self;
        theme(&appearance, &palette, mode, false)?;
        wait("theme application", 12, || {
            let value = state(&f, &qml, &output_rect)?;
            Ok((value["dark"] == (mode == "dark") && value["reduced"] == false).then_some(()))
        })?;
        ipc(&f, &qml, "open", &[name])?;
        let before = wait("surface and target", 12, || {
            let v = state(&f, &qml, &output_rect)?;
            Ok((v["window"]["width"].as_f64().unwrap_or(0.0) > 0.0
                && (name == "dock" || !v["target"].is_null()))
            .then_some(v))
        })?;
        Ok(before)
    }
    fn frames(
        &self,
        name: &str,
        mode: &str,
        before: &Value,
        native_before: &Option<Value>,
        identifier: &Option<Value>,
    ) -> Result<Vec<Value>> {
        let Self {
            f,
            qml,
            output_rect,
            appearance,
            palette,
            ..
        } = self;
        let mut frames = Vec::new();
        for (index, reduced) in [false, true, false].into_iter().enumerate() {
            theme(&appearance, &palette, mode, reduced)?;
            wait("transparency mode", 12, || {
                Ok((state(&f, &qml, &output_rect)?["reduced"] == reduced).then_some(()))
            })?;
            let current = state(&f, &qml, &output_rect)?;
            verify(
                f,
                &current,
                before,
                SurfaceMode {
                    name,
                    mode,
                    reduced,
                },
                (native_before, identifier),
            )?;
            let path = f.out.join(format!("{name}-{mode}-{index}.png"));
            let evidence = wait("painted transparency", 12, || {
                paint(&f, &path, (name, mode), &current, &palette)
            })?;
            frames.push(
                json!({"reduced":reduced,"state":current,"capture":s(&path),"paint":evidence}),
            );
            fs::write(
                f.out.join("last-frames.json"),
                serde_json::to_string_pretty(&frames)?,
            )?;
            if reduced {
                ensure(
                    current["material"]["a"] == 1,
                    "Global material fallback remains translucent",
                )?;
            }
        }
        Ok(frames)
    }
}
struct SurfaceMode<'a> {
    name: &'a str,
    mode: &'a str,
    reduced: bool,
}
fn verify(
    f: &Session,
    current: &Value,
    before: &Value,
    SurfaceMode {
        name,
        mode,
        reduced,
    }: SurfaceMode<'_>,
    (native_before, identifier): (&Option<Value>, &Option<Value>),
) -> Result<()> {
    ensure(
        geometry(&current) == geometry(&before),
        format!("{name} {mode} {reduced} interaction geometry changed"),
    )?;
    ensure(
        current["focused"] == before["focused"],
        format!("{name} keyboard focus changed"),
    )?;
    if let (Some(t), Some(id), Some(previous)) = (title(name), identifier, native_before) {
        let observed = native(&f, t)?.ok_or("Native window vanished")?;
        ensure(
            observed["id"] == *id && observed["rect"] == previous["rect"],
            format!("{name} native identity/geometry changed"),
        )?;
    }
    if name == "dock" {
        ensure(
            current["dock"] == before["dock"],
            "Dock geometry or mask changed",
        )?;
    }
    Ok(())
}
fn point(name: &str, before: &Value) -> Result<(f64, f64)> {
    let point = if name == "dock" {
        let d = &before["dock"];
        (
            number(&d["rect"], "x")? + 12.0 + 1.5 * number(d, "slot")?,
            number(&d["rect"], "y")? + number(d, "height")? - 35.0,
        )
    } else {
        let r = &before["target"];
        (
            number(r, "x")? + number(r, "width")? / 2.0,
            number(r, "y")?
                + if name == "notification" {
                    number(r, "height")? - 8.0
                } else {
                    number(r, "height")? / 2.0
                },
        )
    };
    Ok(point)
}
