use super::*;
fn process_start(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}

pub(super) fn report(
    mut f: Session,
    checks: Vec<Value>,
    Inputs {
        launcher,
        shell_executable,
        sway,
        keyboard,
        assets,
    }: Inputs,
) -> Result<()> {
    let processes = (0..f.child_count())
        .map(|index| {
            let pid = f.child_pid(index);
            json!({"pid":pid,"start":process_start(pid)})
        })
        .collect::<Vec<_>>();
    let mut receipt = json!({"pass":true,"checks":checks,"launcher":launcher,"launcher_sha256":sha_file(&launcher)?,
            "quickshell":shell_executable,"quickshell_sha256":sha_file(&shell_executable)?,"sway":sway,
            "keyboard":keyboard,"input_method":env!("LUMEN_TEST_INPUT_METHOD"),
            "assets":lumen_search_native_fixture::sha_assets(&assets)?,"owned_processes":processes,
            "processes_before_reap":f.process_status()});
    let output = f.out.clone();
    drop(f);
    for process in &processes {
        let pid = process["pid"].as_u64().ok_or("pid")?;
        let now = process_start(u32::try_from(pid)?);
        ensure(
            now.is_none() || process["start"].as_str() != now.as_deref(),
            "Owned native child remained after reap",
        )?;
    }
    receipt["owned_children_reaped"] = json!(true);
    fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    println!("PASS composition {}", checks.len());
    Ok(())
}
