use super::*;

fn check_transition(case: &str, value: &Value) -> Result<()> {
    let expected = if case == "low" { "discharging" } else { case };
    let percent = match case {
        "low" => 9,
        "charged" => 100,
        "empty" => 0,
        _ => 42,
    };
    expect(
        value["present"] == true
            && value["state"] == expected
            && value["percentage"].as_f64() == Some(f64::from(percent))
            && value["low"] == matches!(case, "low" | "empty"),
        &format!("Wrong battery transition for {case}: {value}"),
    )?;
    Ok(())
}

pub(super) async fn transitions(
    root: &Path,
    binary: &std::path::Path,
    address: &str,
    conn: &Connection,
) -> Result<Vec<Value>> {
    let mut checks = Vec::new();
    for case in [
        "charging",
        "discharging",
        "low",
        "charged",
        "empty",
        "absent",
        "invalid",
    ] {
        set_case(conn, case).await?;
        let value = snapshot(root, address, binary)?;
        if case == "absent" {
            expect(
                value["available"] == true
                    && value["present"] == false
                    && value["percentage"].is_null(),
                "Absent battery leaked a percentage",
            )?;
        } else if case == "invalid" {
            expect(
                value["available"] == false && value["percentage"].is_null(),
                "Invalid battery was accepted",
            )?;
        } else {
            check_transition(case, &value)?;
        }
        checks.push(json!({"case":case,"status":value}));
    }
    Ok(checks)
}

pub(super) async fn loss(
    root: &Path,
    binary: &std::path::Path,
    address: &str,
    conn: &Connection,
    checks: &mut Vec<Value>,
) -> Result<()> {
    set_case(conn, "owner-loss").await?;
    let value = snapshot(root, address, binary)?;
    expect(
        value["available"] == false && value["percentage"].is_null(),
        "Owner loss did not invalidate snapshot",
    )?;
    checks.push(json!({"case":"owner-lost-during-reply","status":value}));
    wait_owner(conn, false).await?;
    let value = snapshot(root, address, binary)?;
    expect(
        value["available"] == false && value["percentage"].is_null(),
        "Absent provider did not invalidate snapshot",
    )?;
    checks.push(json!({"case":"provider-absent","status":value}));
    Ok(())
}

pub(super) async fn replacement(
    root: &Path,
    binary: &std::path::Path,
    address: &str,
    conn: &Connection,
    checks: &mut Vec<Value>,
) -> Result<()> {
    wait_owner(conn, true).await?;
    set_case(conn, "charging").await?;
    let value = snapshot(root, address, binary)?;
    expect(
        value["state"] == "charging" && value["percentage"].as_f64() == Some(42.),
        "Replacement provider did not refresh",
    )?;
    checks.push(json!({"case":"provider-replaced","status":value}));
    Ok(())
}
