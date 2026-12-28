use super::*;

pub(super) async fn transitions(
    binary: &std::path::Path,
    root: &Path,
    address: &str,
    conn: &Connection,
) -> Result<Vec<Value>> {
    let mut records = Vec::new();
    for (case, phase, connectivity) in [
        ("full", "connected", "full"),
        ("portal", "connected", "portal"),
        ("limited", "connected", "limited"),
        ("none", "connected", "none"),
        ("unknown", "connected", "unknown"),
        ("disabled", "disabled", "unknown"),
        ("disconnected", "disconnected", "unknown"),
        ("associating", "associating", "unknown"),
        ("acquiring", "acquiring", "unknown"),
        ("unchecked", "connected", "unknown"),
        ("unavailable", "unavailable", "unknown"),
    ] {
        set_case(conn, case).await?;
        let value = snapshot(root, address, binary, Some("wlan0"))?;
        expect(
            value["phase"] == phase && value["connectivity"] == connectivity,
            &format!("Wrong connectivity transition for {case}: {value}"),
        )?;
        records.push(json!({"case":case,"status":value}));
    }
    expect(
        snapshot(root, address, binary, None)?["phase"] == "unavailable",
        "No-interface unavailable phase was lost",
    )?;
    Ok(records)
}

pub(super) async fn owner_loss(
    binary: &std::path::Path,
    root: &Path,
    processes: &mut Processes,
    address: &str,
    conn: &Connection,
) -> Result<()> {
    set_case(conn, "owner-loss").await?;
    expect(
        snapshot(root, address, binary, Some("wlan0"))?["statusSource"] == "supplicant",
        "Snapshot accepted a retired NetworkManager owner",
    )?;
    wait_owner(conn, false).await?;
    processes.0[1].kill()?;
    processes.0[1].wait()?;
    Ok(())
}

pub(super) async fn replacement(
    binary: &std::path::Path,
    root: &Path,
    processes: &mut Processes,
    address: &str,
    conn: &Connection,
) -> Result<()> {
    wait_owner(conn, true).await?;
    expect(
        snapshot(root, address, binary, Some("wlan0"))?["connectivity"] == "full",
        "Replacement NetworkManager owner did not refresh",
    )?;
    processes.0[2].kill()?;
    processes.0[2].wait()?;
    wait_owner(conn, false).await?;
    expect(
        snapshot(root, address, binary, Some("wlan0"))?["statusSource"] == "supplicant",
        "Missing NetworkManager service did not clear facts",
    )?;
    Ok(())
}

pub(super) fn unavailable(
    binary: &std::path::Path,
    root: &Path,
    processes: &mut Processes,
    address: &str,
) -> Result<()> {
    processes.0[0].kill()?;
    processes.0[0].wait()?;
    let started = Instant::now();
    expect(
        snapshot(root, address, binary, Some("wlan0"))?["statusSource"] == "supplicant",
        "Dead private bus did not clear facts",
    )?;
    expect(
        started.elapsed() < Duration::from_secs(3),
        "Dead private bus did not fail promptly",
    )?;
    Ok(())
}

pub(super) fn report(output: &std::path::Path, records: &[Value]) -> Result<()> {
    fs::write(
        output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&json!({
                "passed":true,"cases":records,"checks":[
                    "actual per-device transitions","global Ethernet full never overrides Wi-Fi",
                    "unchecked service unknown","owner loss refuses snapshot","new owner fresh facts",
                    "service loss clears facts","activation-free private bus","actual bus daemon loss"
                ]
            }))?
        ),
    )?;
    println!("PASS actual private connectivity transitions and owner loss/replacement");
    Ok(())
}
