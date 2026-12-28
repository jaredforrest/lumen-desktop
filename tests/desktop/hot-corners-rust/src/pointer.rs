use super::*;
pub(super) fn hysteresis(driver: &mut Driver<'_>) -> Result<()> {
    driver.warp(100.0, 100.0)?;
    require(
        driver.subscriber.events.is_empty(),
        "Warp generated a corner event",
    )?;
    driver.enter(
        0.0,
        0.0,
        Some("top-left"),
        &[
            ("locked", json!(false)),
            ("fullscreen", json!(false)),
            ("adjacent", json!(false)),
        ],
    )?;
    let before = driver.subscriber.events.len();
    driver.motion(5.0, 5.0)?;
    driver.motion(-5.0, -5.0)?;
    require(
        driver.subscriber.events.len() == before,
        "Corner hysteresis did not latch",
    )?;
    driver.motion(10.0, 10.0)?;
    require(
        driver.subscriber.latest()?["corner"].is_null(),
        "Corner exit missing",
    )?;
    Ok(())
}
pub(super) fn adjacent(driver: &mut Driver<'_>) -> Result<()> {
    driver.enter(1279.5, 0.0, Some("top-right"), &[("adjacent", json!(true))])?;
    driver.motion(-20.0, 20.0)?;
    require(
        driver.subscriber.latest()?["corner"].is_null(),
        "Adjacent corner exit missing",
    )?;
    driver.enter(
        0.0,
        719.5,
        Some("bottom-left"),
        &[("adjacent", json!(false)), ("output", json!("HEADLESS-1"))],
    )?;
    driver.motion(20.0, -20.0)?;
    driver.enter(
        1279.5,
        719.5,
        Some("bottom-right"),
        &[("adjacent", json!(true)), ("output", json!("HEADLESS-1"))],
    )?;
    driver.motion(-20.0, -20.0)?;
    driver.enter(
        2559.5,
        0.0,
        Some("top-right"),
        &[("adjacent", json!(false)), ("output", json!("HEADLESS-2"))],
    )?;
    driver.motion(-20.0, 20.0)?;
    Ok(())
}
pub(super) fn drag(driver: &mut Driver<'_>) -> Result<()> {
    driver.warp(20.0, 20.0)?;
    driver.button("p")?;
    let before = driver.subscriber.events.len();
    driver.warp(0.25, 0.25)?;
    driver.motion(-0.25, -0.25)?;
    require(
        driver.subscriber.events.len() == before + 1
            && driver.subscriber.latest()?["corner"].is_null(),
        "Drag activated a corner",
    )?;
    driver.button("r")?;
    let before = driver.subscriber.events.len();
    driver.motion(0.1, 0.1)?;
    require(
        driver.subscriber.events.len() == before,
        "Release reactivated occupied corner",
    )?;
    driver.motion(20.0, 20.0)?;
    Ok(())
}
pub(super) fn keyboard(
    options: &Options,
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
    pointer: usize,
) -> Result<()> {
    let keyboard = children.launch(
        &options.keyboard,
        &["-M", "shift", "-s", "1200", "-m", "shift"],
        envs,
        &options.output.join("keyboard.log"),
        false,
    )?;
    thread::sleep(Duration::from_millis(250));
    let before;
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        driver.enter(
            0.0,
            0.0,
            Some("top-left"),
            &[("modifiers", json!(["shift"]))],
        )?;
        before = driver.subscriber.events.len();
    }
    children.wait(keyboard, 3)?;
    subscriber.collect(Duration::from_millis(150))?;
    require(
        subscriber.events.len() == before,
        "Keyboard exit generated a corner action",
    )?;
    Driver {
        pointer: &mut children.0[pointer],
        subscriber: subscriber,
        envs: envs,
    }
    .motion(20.0, 20.0)?;
    Ok(())
}
pub(super) fn fullscreen(
    options: &Options,
    envs: &Environment,
    children: &mut Children,
    subscriber: &mut Subscriber,
    pointer: usize,
) -> Result<()> {
    let _foot = children.launch(
        Path::new("foot"),
        &["--app-id=corner-test", "sleep", "120"],
        envs,
        &options.output.join("foot.log"),
        false,
    )?;
    thread::sleep(Duration::from_millis(500));
    ipc("[app_id=\"corner-test\"] fullscreen enable", envs)?;
    thread::sleep(Duration::from_millis(200));
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        driver.enter(0.0, 0.0, Some("top-left"), &[("fullscreen", json!(true))])?;
        driver.motion(20.0, 20.0)?;
    }
    ipc("[app_id=\"corner-test\"] fullscreen disable", envs)?;
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: subscriber,
            envs: envs,
        };
        driver.enter(0.0, 0.0, Some("top-left"), &[("fullscreen", json!(false))])?;
    }
    Ok(())
}
