use super::*;

pub(super) fn start_bus(processes: &mut Processes, mut command: Command) -> Result<String> {
    let mut bus = command.spawn()?;
    let mut ready = libc::pollfd {
        fd: bus.stdout.as_ref().ok_or("Missing bus output")?.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // The private bus must announce its address promptly, including when the guard rejects it.
    let observed = unsafe { libc::poll(&mut ready, 1, 5000) };
    if observed <= 0 || ready.revents & libc::POLLIN == 0 {
        let _ = bus.kill();
        let _ = bus.wait();
        return Err("Private bus failed to start within five seconds".into());
    }
    let mut address = String::new();
    BufReader::new(bus.stdout.take().ok_or("Missing bus output")?).read_line(&mut address)?;
    expect(
        address.starts_with("unix:"),
        "Private bus did not publish an address",
    )?;
    let address = address.trim().to_owned();
    processes.0.push(bus);
    Ok(address)
}
