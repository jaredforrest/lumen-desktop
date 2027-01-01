use super::*;

pub(super) fn start_bus(processes: &mut Processes, mut command: Command) -> Result<String> {
    // Register before validation so every error path kills and reaps the bus.
    processes.0.push(command.spawn()?);
    let bus = processes.0.last_mut().ok_or("Missing private bus child")?;
    let mut ready = libc::pollfd {
        fd: bus.stdout.as_ref().ok_or("Missing bus output")?.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // The private bus must announce its address promptly, including when the guard rejects it.
    // SAFETY: poll has one writable pollfd and the child still owns its
    // stdout pipe until the readiness check returns.
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        return Err("Private bus failed to start within five seconds".into());
    }
    let mut address = String::new();
    BufReader::new(bus.stdout.take().ok_or("Missing bus output")?).read_line(&mut address)?;
    expect(
        address.starts_with("unix:"),
        "Private bus did not publish an address",
    )?;
    Ok(address.trim().to_owned())
}
