use crate::harness::{Fixture, Options, Result, require, wait, wait_true};
use serde_json::{Value, json};
use std::fs;

fn window(state: &Value, app: &str) -> bool {
    state["windows"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row["app"] == app))
}
fn titled(state: &Value, title: &str) -> bool {
    state["windows"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row["title"] == title))
}
fn clean_shell(fixture: &Fixture) -> Result<()> {
    let log = fs::read_to_string(fixture.options.output.join("shell.log"))?;
    for error in [
        "TypeError:",
        "ReferenceError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
    ] {
        require(!log.contains(error), format!("Shell error {error}: {log}"))?;
    }
    Ok(())
}
mod files;
mod session;
mod window;
pub fn run(options: Options) -> Result<(Vec<&'static str>, Value)> {
    let mut f = Fixture::new(options)?;
    initial(&mut f)?;
    let mut checks = vec![
        "Installed bridge imports the shared runtime and watches actual native focus",
        "Physical Return closes the captured original window despite mutable selectedWindow replacement; bystander \
            remains",
    ];
    window::run(&mut f, &mut checks)?;
    session::run(&mut f, &mut checks)?;
    files::run(&mut f, &mut checks)?;
    clean_shell(&f)?;
    Ok((
        checks,
        json!({"source":"Installed owned shell components with fixture-only session stub"}),
    ))
}

fn initial(f: &mut Fixture) -> Result<()> {
    f.client("menu-source")?;
    f.client("menu-bystander")?;
    f.open_menu("Application", "menu-source")?;
    f.key(&["-k", "Down", "-k", "Down"])?;
    f.ipc("retarget", &["menu-bystander"])?;
    f.key(&["-k", "Return"])?;
    wait_true("command dismissal", || Ok(f.state()?["menu"] == ""))?;
    require(
        window(&f.state()?, "menu-bystander"),
        "Bystander was closed",
    )?;
    wait_true("captured close source", || {
        Ok(!window(&f.state()?, "menu-source"))
    })?;
    Ok(())
}
