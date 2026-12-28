use super::*;

pub(super) fn kill_shell(
    f: &mut Fixture,
    shell: usize,
    held: &&str,
    cycle: usize,
    expected: &mut [String; 2],
) -> Result<u32> {
    focus(f, "A")?;
    if *held == "menu" {
        menu(f)?;
    } else {
        dock(f)?;
    }
    let old_pid = f.processes[shell].0.id();
    require(
        f.processes[shell].alive()?,
        "Shell died before requested crash",
    )?;
    unsafe {
        libc::kill(old_pid as i32, libc::SIGKILL);
    }
    let dead = f.processes[shell].0.wait()?;
    require(
        dead.signal() == Some(libc::SIGKILL),
        "Shell did not die by SIGKILL",
    )?;
    let suffix = format!(" gap{}", cycle + 1);
    expected[0].push_str(&suffix);
    text(f, &suffix)?;
    wait_true("typing after shell death", || {
        Ok(document(f, "A")?["text"] == expected[0])
    })?;
    Ok(old_pid)
}

pub(super) fn restart(
    f: &mut Fixture,
    qml: &std::path::Path,
    cycle: usize,
) -> Result<(usize, f64)> {
    let start = Instant::now();
    let shell = f.launch(
        Path::new("quickshell"),
        &["-p", qml.to_str().ok_or("QML path UTF-8")?],
        &format!("shell-{}.log", cycle + 1),
    )?;
    wait_true("restarted useful shell", || ready(f))?;
    menu(f)?;
    let elapsed = start.elapsed().as_secs_f64();
    require(elapsed <= 5.0, format!("Recovered menu took {elapsed:.2}s"))?;
    release(f)?;
    focus(f, "B")?;
    Ok((shell, elapsed))
}

pub(super) fn verify_typing(
    f: &mut Fixture,
    cycle: usize,
    expected: &mut [String; 2],
) -> Result<()> {
    let restored = format!(" restored{}", cycle + 1);
    expected[1].push_str(&restored);
    text(f, &restored)?;
    wait_true("typing after recovered menu", || {
        Ok(document(f, "B")?["text"] == expected[1])
    })?;
    dock(f)?;
    release(f)?;
    let dock_text = format!(" dock{}", cycle + 1);
    expected[1].push_str(&dock_text);
    text(f, &dock_text)?;
    wait_true("typing after recovered dock", || {
        Ok(document(f, "B")?["text"] == expected[1])
    })?;
    Ok(())
}

pub(super) fn verify_clients(
    f: &mut Fixture,
    clients: &[(&'static str, usize)],
    before: &[Value],
    expected: &[String; 2],
) -> Result<()> {
    let current = windows(f)?;
    require(
        current.len() == 2,
        "Recovery duplicated or lost client windows",
    )?;
    for (index, (name, client_index)) in clients.iter().enumerate() {
        require(
            f.processes[*client_index].alive()?,
            format!("Client {name} exited"),
        )?;
        require(
            identity(f.processes[*client_index].0.id())? == before[index]["identity"],
            "Client process identity changed",
        )?;
        require(
            window(f, name)?["id"] == before[index]["container"],
            "Compositor container identity changed",
        )?;
        let status = document(f, name)?;
        require(
            status["modified"] == true && status["text"] == expected[index],
            format!("Dirty document {name} changed"),
        )?;
    }
    let tracked = probe(f)?["windows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|item| {
            item["app"]
                .as_str()
                .is_some_and(|value| value.starts_with("org.lumen.Recovery"))
        })
        .count();
    require(tracked == 2, "Recovered shell did not track both clients")?;
    Ok(())
}
