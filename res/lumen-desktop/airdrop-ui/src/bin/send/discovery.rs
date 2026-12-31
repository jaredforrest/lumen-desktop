use super::{
    Child, Command, Duration, Instant, Receiver, Stdio, Write, lines, message, mpsc,
    progress, stop_group, streaming_child,
};
pub(super) fn peers(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let (address, rest) = line.split_once(char::is_whitespace)?;
            if address.len() != 17
                || !address
                    .split(':')
                    .all(|part| part.len() == 2 && part.chars().all(|ch| ch.is_ascii_hexdigit()))
            {
                return None;
            }
            let (_, name) = rest.split_once("]:8770")?;
            let name = name.trim();
            let name = if name.is_empty() || name == "(no response)" || name == "(anonymous)" {
                "Nearby device"
            } else {
                name
            };
            Some((
                address.to_ascii_lowercase(),
                name.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(80)
                    .collect(),
            ))
        })
        .collect()
}

fn lookup_peers() -> Result<Option<Vec<(String, String)>>, String> {
    let mut progress = progress("Finding nearby devices…")?;
    let mut lookup = streaming_child(Command::new("iphone-airdrop").args(["peers", "--stream"]))?;
    let output = lines(&mut lookup);
    let found = collect_peers(&mut progress, output)?;
    if lookup
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        stop_group(&mut lookup);
    }
    if progress
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        let _ = progress.kill();
    }
    let _ = progress.wait();
    Ok(found)
}
type Peer = (String, String);
fn collect_peers(
    progress: &mut Child,
    output: Receiver<String>,
) -> Result<Option<Vec<Peer>>, String> {
    let mut found = Vec::new();
    let mut first_seen = None;
    let deadline = Instant::now() + Duration::from_secs(34);
    let mut cancelled = false;
    while Instant::now() < deadline {
        if progress
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_some()
        {
            cancelled = true;
            break;
        }
        match output.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => {
                for item in peers(&line) {
                    if !found.contains(&item) {
                        found.push(item);
                        first_seen.get_or_insert_with(Instant::now);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if first_seen
            .is_some_and(|instant: Instant| instant.elapsed() >= Duration::from_millis(1500))
        {
            break;
        }
    }
    Ok(if cancelled { None } else { Some(found) })
}

pub(super) fn select_peer() -> Result<Option<String>, String> {
    let Some(found) = lookup_peers()? else {
        return Ok(None);
    };
    if found.is_empty() {
        message(
            "warning",
            "No AirDrop device is nearby. Check the iPhone's AirDrop setting and try again.",
        );
        return Ok(None);
    }
    let rows: Vec<String> = found
        .iter()
        .map(|(address, name)| format!("{name}  ·  {address}"))
        .collect();
    let mut picker = Command::new("rofi")
        .args(["-no-config", "-dmenu", "-no-custom", "-p", "AirDrop to"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut input) = picker.stdin.take() {
        let _ = writeln!(input, "{}", rows.join("\n"));
    }
    let selection = picker
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !selection.status.success() {
        return Ok(None);
    }
    let selected = String::from_utf8_lossy(&selection.stdout).trim().to_owned();
    Ok(rows
        .iter()
        .position(|row| row == &selected)
        .map(|index| found[index].0.clone()))
}
