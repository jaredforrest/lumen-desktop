use super::*;
pub(super) fn locker(
    options: &Options,
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
) -> Result<()> {
    let locker = children.launch(
        &options.lock,
        &[],
        envs,
        &options.output.join("lock.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(300));
    subscriber.collect(Duration::from_millis(150))?;
    require(
        subscriber.latest()?["corner"].is_null() && subscriber.latest()?["locked"] == true,
        "Session lock did not inhibit occupied corner",
    )?;
    children.0[locker]
        .stdin
        .as_mut()
        .ok_or("Locker input missing")?
        .write_all(b"u\n")?;
    children.wait(locker, 3)?;
    subscriber.collect(Duration::from_millis(150))?;
    require(
        subscriber.latest()?["corner"].is_null() && subscriber.latest()?["locked"] == false,
        "Unlock did not clear lock fact",
    )?;
    Ok(())
}
pub(super) fn unlock(
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
    pointer: usize,
) -> Result<()> {
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        let before = driver.subscriber.events.len();
        driver.motion(0.1, 0.1)?;
        require(
            driver.subscriber.events.len() == before,
            "Unlock reactivated occupied corner",
        )?;
        driver.motion(20.0, 20.0)?;
        driver.enter(0.0, 0.0, Some("top-left"), &[("locked", json!(false))])?;
        driver.motion(20.0, 20.0)?;
    }
    Ok(())
}
pub(super) fn locked_entry(
    options: &Options,
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
    pointer: usize,
) -> Result<()> {
    let locker = children.launch(
        &options.lock,
        &[],
        envs,
        &options.output.join("locked-entry.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(300));
    subscriber.collect(Duration::from_millis(150))?;
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        driver.enter(0.0, 0.0, None, &[("locked", json!(true))])?;
    }
    children.0[locker]
        .stdin
        .as_mut()
        .ok_or("Locker input missing")?
        .write_all(b"u\n")?;
    children.wait(locker, 3)?;
    subscriber.collect(Duration::from_millis(150))?;
    Ok(())
}
pub(super) fn release(
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
    pointer: usize,
) -> Result<()> {
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        let before = driver.subscriber.events.len();
        driver.motion(0.1, 0.1)?;
        require(
            driver.subscriber.events.len() == before,
            "Locked entry reactivated after unlock",
        )?;
        driver.motion(20.0, 20.0)?;
        driver.enter(0.0, 0.0, Some("top-left"), &[("locked", json!(false))])?;
    }
    Ok(())
}
