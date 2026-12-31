use super::*;

pub(super) fn open_page(transport: &mut PipeTransport, html: &str) -> Result<String> {
    let targets = request(transport, None, "Target.getTargets", json!({}))?;
    let target = targets["targetInfos"]
        .as_array()
        .and_then(|targets| targets.iter().find(|target| target["type"] == "page"))
        .ok_or_else(|| fail("Browser page target absent"))?;
    let session = request(
        transport,
        None,
        "Target.attachToTarget",
        json!({"targetId":target["targetId"],"flatten":true}),
    )?["sessionId"]
        .as_str()
        .ok_or_else(|| fail("Browser session absent"))?
        .to_owned();
    for method in ["Page.enable", "DOM.enable", "CSS.enable"] {
        request(transport, Some(&session), method, json!({}))?;
    }
    let url = format!(
        "data:text/html;charset=utf-8;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(html)
    );
    request(
        transport,
        Some(&session),
        "Page.navigate",
        json!({"url":url}),
    )?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let ready = request(
            transport,
            Some(&session),
            "Runtime.evaluate",
            json!({"expression":"document.title==='Font policy fixture'&&document.readyState==='complete'",
                    "returnByValue":true}),
        )?;
        if ready["result"]["value"] == true {
            break;
        }
        if Instant::now() >= deadline {
            return Err(fail("Synthetic font page readiness deadline"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    request(
        transport,
        Some(&session),
        "Runtime.evaluate",
        json!({"expression":"document.fonts.ready.then(()=>true)","awaitPromise":true,"returnByValue":true}),
    )?;
    Ok(session)
}

pub(super) fn observe(
    transport: &mut PipeTransport,
    session: &str,
    rows: &[Value],
    output: &Path,
) -> Result<Vec<Value>> {
    let document =
        request(transport, Some(session), "DOM.getDocument", json!({}))?["root"]["nodeId"]
            .as_i64()
            .ok_or_else(|| fail("DOM root missing"))?;
    let mut observations = Vec::new();
    for (index, case) in rows.iter().enumerate() {
        let node = request(
            transport,
            Some(session),
            "DOM.querySelector",
            json!({"nodeId":document,"selector":format!("#case-{index}")}),
        )?["nodeId"]
            .as_i64()
            .ok_or_else(|| fail("Font case node missing"))?;
        let fonts = request(
            transport,
            Some(session),
            "CSS.getPlatformFontsForNode",
            json!({"nodeId":node}),
        )?["fonts"]
            .as_array()
            .cloned()
            .ok_or_else(|| fail("Platform font observation missing"))?;
        let observation = json!({"case":case,"fonts":fonts});
        observations.push(observation.clone());
        fs::write(
            output.join("observations.json"),
            format!("{}\n", serde_json::to_string_pretty(&observations)?),
        )?;
        validate_selection(case, &fonts)?;
    }
    Ok(observations)
}

fn validate_selection(case: &Value, fonts: &[Value]) -> Result<()> {
    let expected = case["expectedFamilies"].as_array().unwrap();
    let count = fonts
        .iter()
        .map(|font| font["glyphCount"].as_u64().unwrap_or(0))
        .sum::<u64>();
    if fonts.is_empty()
        || count != case["expectedGlyphCount"].as_u64().unwrap()
        || fonts.iter().any(|font| {
            font["glyphCount"].as_u64().unwrap_or(0) == 0 || !expected.contains(&font["familyName"])
        })
    {
        return Err(fail(format!("Font case failed: {}", case["name"])));
    }
    Ok(())
}
