use super::*;
pub(super) fn collect(f: &mut Session, pointer: usize, qml: &Path) -> Result<Vec<Value>> {
    let plan = [
        ("HEADLESS-1", 1.0),
        ("HEADLESS-2", 1.25),
        ("HEADLESS-2", 1.5),
        ("HEADLESS-2", 2.0),
        ("HEADLESS-1", 1.0),
        ("HEADLESS-1", 1.25),
        ("HEADLESS-1", 1.5),
        ("HEADLESS-2", 2.0),
        ("HEADLESS-2", 1.25),
        ("HEADLESS-1", 1.5),
    ];
    let mut records = Vec::new();
    for (kind, title) in [("native", "Scale specimen"), ("owned", "Desktop Help")] {
        let (initial, identity) = initial_window(f, qml, kind, title)?;
        let subject = Subject {
            kind,
            title,
            identity,
        };
        let mut baseline = None;
        for (index, (output, scale)) in plan.iter().enumerate() {
            let current = move_window(f, subject, index, &initial, (output, *scale))?;
            let (before, logical) = measure(f, qml, kind, index, &mut baseline)?;
            let display = output_map(f)?
                .remove(*output)
                .ok_or("Active output missing")?;
            let box_ = &current["rect"];
            inside(&current, &display)?;
            let image = f.out.join(format!("{kind}-{index}-{scale}.png"));
            let painted = wait("painted mixed output", 15, || {
                paint::paint(
                    f,
                    &image,
                    kind,
                    Output {
                        output,
                        scale: *scale,
                        display: &display,
                    },
                    (box_, &before),
                )
            })?;
            exercise(f, pointer, qml, subject, (&current, &before))?;
            let record = json!({"kind":kind,"index":index,"scale":scale,"output":display,"window":current,
                    "physical":painted["physical"],"logical":logical,"paint":painted,"state":state(&f,&qml)?,
                    "capture":s(&image)});
            fs::write(
                f.out.join("last-state.json"),
                serde_json::to_string_pretty(&record)?,
            )?;
            records.push(record);
        }
        if kind == "owned" {
            input::close(f, pointer, qml, title)?;
        }
    }
    Ok(records)
}
fn move_window(
    f: &Session,
    Subject {
        kind,
        title,
        identity,
    }: Subject<'_>,
    index: usize,
    initial: &Value,
    (output, scale): (&str, f64),
) -> Result<Value> {
    f.ipc(&format!("output {output} scale {scale}"))?;
    f.ipc(&format!(
        "[con_id={identity}] move container to output {output}"
    ))?;
    f.ipc(&format!("[con_id={identity}] move position center"))?;
    wait("moved window", 15, || {
        Ok(f.window(title)?.filter(|n| n["id"] == identity))
    })?;
    f.ipc(&format!("[con_id={identity}] focus"))?;
    let current = f.window(title)?.ok_or("Window vanished")?;
    ensure(
        current["window_rect"]["width"] == initial["window_rect"]["width"]
            && current["window_rect"]["height"] == initial["window_rect"]["height"],
        format!("{kind} {index} window_rect changed"),
    )?;
    Ok(current)
}
fn measure(
    f: &Session,
    qml: &Path,
    kind: &str,
    index: usize,
    baseline: &mut Option<Value>,
) -> Result<(Value, Value)> {
    let before = state(&f, &qml)?;
    let logical = logical(&before);
    if let Some(base) = &*baseline {
        ensure(
            *base == logical,
            format!("{kind} {index} logical layout changed: {base} {logical}"),
        )?
    } else {
        *baseline = Some(logical.clone())
    }
    Ok((before, logical))
}
fn inside(current: &Value, display: &Value) -> Result<()> {
    let rect = &display["rect"];
    let box_ = &current["rect"];
    ensure(
        axis(rect, box_, "x", "width")? && axis(rect, box_, "y", "height")?,
        format!("Window escaped output: {display} {current}"),
    )?;
    Ok(())
}

fn axis(rect: &Value, box_: &Value, start: &str, size: &str) -> Result<bool> {
    let origin = number(rect, start)?;
    let at = number(box_, start)?;
    Ok(origin <= at && at + number(box_, size)? <= origin + number(rect, size)?)
}
fn initial_window(f: &Session, qml: &Path, kind: &str, title: &str) -> Result<(Value, i64)> {
    open(&f, &qml, kind)?;
    let initial = wait(title, 15, || {
        Ok(f.window(title)?
            .filter(|n| kind != "native" || n["deco_rect"]["height"] == 32))
    })?;
    let identity = initial["id"].as_i64().ok_or("Window id missing")?;
    Ok((initial, identity))
}
fn exercise(
    f: &mut Session,
    pointer: usize,
    qml: &Path,
    Subject {
        kind,
        title,
        identity,
    }: Subject<'_>,
    (current, before): (&Value, &Value),
) -> Result<()> {
    let box_ = &current["rect"];
    if kind == "native" {
        input::native(f, pointer, qml, box_, before)?;
        input::fullscreen(f, pointer, title, identity, current)?;
    } else {
        input::search(f, pointer, qml, (box_, before), title)?;
        input::type_query(f, qml, before)?;
    }
    Ok(())
}
