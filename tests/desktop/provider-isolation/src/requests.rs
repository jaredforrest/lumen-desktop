use super::*;

pub(super) fn system_request(name: &str, invoked: &Path) -> Result<bool> {
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") && name == "lumen-privacy-status" {
        println!(
            "{}",
            json!({"encryption":{"value":"On","detail":"Synthetic encrypted test disk."},
                    "secureBoot":{"value":"On","detail":"Synthetic verified boot state."},
                    "biometrics":{"value":"Not configured",
                        "detail":"No fingerprint reader is connected to this test session."}})
        );
        return Ok(true);
    }
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1")
        && name == "lumen-portal-permissions"
    {
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        let request: Value = serde_json::from_str(&line)?;
        if request["action"] != "list" {
            return Err("Review permissions reject mutations".into());
        }
        println!(
            "{}",
            json!({"available":true,"rows":[],"coverage":[{"capability":"screen capture","state":"available"}]})
        );
        return Ok(true);
    }
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") && name == "lumen-system-controls" {
        let output = invoked
            .parent()
            .and_then(Path::parent)
            .ok_or("Missing review output")?;
        print!(
            "{}",
            serve("system", output, env::args().nth(1).as_deref(), "")?
        );
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn device_request(name: &str) -> Result<bool> {
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") && name == "lumen-display-settings"
    {
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        print!("{}", review_displays(&line)?);
        return Ok(true);
    }
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") && name == "lumen-nearby-sharing" {
        if env::args().nth(1).as_deref() != Some("status") {
            return Err("Review sharing rejects actions".into());
        }
        println!(
            "{}",
            json!({"available":true,"active":true,"canSend":true,"detail":"Contacts Only"})
        );
        return Ok(true);
    }
    if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1")
        && name == "desktop-network-diagnose"
    {
        if !matches!(
            env::args().nth(1).as_deref(),
            Some("--cached" | "--refresh")
        ) {
            return Err("Review network discovery is read-only".into());
        }
        println!(
            "{}",
            json!({"status":"online","reason":"healthy","message":"Connected via Studio Wi-Fi",
                    "routes":{"4":{"available":true,"interface":"wlan0"},"6":{"available":false,"interface":""}},
                    "dns":{"status":"resolved"},"vpn":{"state":"disconnected","selected_route":false,
                        "locked_down":false},"checks":[{"ok":true}]})
        );
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn helper(name: &str, invoked: &Path) -> Result<bool> {
    if name == "lumen-fixture-calendar" || name == "lumen-calendar" {
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        print!(
            "{}",
            if env::var("LUMEN_REVIEW_POPULATED").as_deref() == Ok("1") {
                populated_calendar(&line)?
            } else {
                calendar(&line)?
            }
        );
        return Ok(true);
    }
    if let Some(kind) = name.strip_suffix("-unavailable-provider") {
        let mut line = String::new();
        if kind == "vpn" {
            io::stdin().lock().read_line(&mut line)?;
        }
        let command = env::args().nth(1);
        let output = invoked.parent().ok_or("Provider helper has no parent")?;
        print!("{}", serve(kind, output, command.as_deref(), &line)?);
        return Ok(true);
    }
    Ok(false)
}
