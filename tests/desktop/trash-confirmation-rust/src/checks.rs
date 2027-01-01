use super::confirmation::*;
use super::report::*;
use super::startup::*;
use super::*;
pub(super) fn inner(options: &Options) -> Result<()> {
    let Prepared {
        mut fixture,
        runtime,
        repo,
        trash,
        home,
        first,
        second,
    } = prepare(options)?;
    let mut children = Children(Vec::new());
    let mut checks = Vec::new();
    sway(&mut fixture, &mut children, options, &runtime)?;
    file_jobs(&fixture, &mut children, &runtime)?;
    let shell = start(&fixture, &mut children)?;
    let pointer = input(options, &fixture, &mut children)?;
    cancel(&fixture, &first)?;
    checks.push("Actual Return activates default Cancel without deleting captured item");
    escape(&fixture, &first)?;
    checks.push("Actual Escape retires pending confirmation without deletion");
    let late = prepare_empty(&fixture, &trash, &home)?;
    empty(&fixture, &mut children, pointer, (&first, &second), &late)?;
    checks.push(
        "Actual pointer confirms captured Empty Trash; later arrival excluded at enlarged text",
    );
    select(&fixture, &late)?;
    replace(&fixture, &mut children, pointer, &late)?;
    checks.push("Replaced selected path produces truthful kept/partial outcome without deleting replacement");
    restart(&fixture, &mut children, shell, &late)?;
    checks.push(
        "Private shell restart reads retained outcome and never replays destructive confirmation",
    );
    logs(&fixture)?;
    report(&fixture, options, &repo, &checks)?;
    Ok(())
}
fn logs(fixture: &Fixture) -> Result<()> {
    let log = fs::read_to_string(fixture.out.join("shell.log"))?;
    for marker in [
        "ReferenceError:",
        "TypeError:",
        "Binding loop",
        "Failed to load configuration",
        "Cannot assign",
        "Unable to assign",
    ] {
        require(!log.contains(marker), "QML emitted a runtime error")?;
    }
    Ok(())
}
fn start(fixture: &Fixture, children: &mut Children) -> Result<usize> {
    let shell = children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    wait("Trash rows and controller", || {
        let state = fixture.state()?;
        Ok((state["ready"] == true
            && state["controller"] == true
            && state["rows"].as_array().is_some_and(|rows| rows.len() == 2))
        .then_some(()))
    })?;
    Ok(shell)
}
fn restart(fixture: &Fixture, children: &mut Children, shell: usize, late: &Path) -> Result<()> {
    let before =
        last_operation(&fixture.state()?).ok_or("Retained operation missing")?["id"].clone();
    children.stop(shell, 5)?;
    let shell = children.launch(
        "quickshell",
        &["-p", fixture.qml.to_str().ok_or("QML path invalid")?],
        &fixture.envs,
        &fixture.out.join("shell.log"),
        false,
    )?;
    require(children.0[shell].id() > 0, "Shell restart failed")?;
    wait("retained result after restart", || {
        let state = fixture.state()?;
        Ok((state["ready"] == true
            && state["controller"] == true
            && last_operation(&state).is_some())
        .then_some(()))
    })?;
    require(
        last_operation(&fixture.state()?).ok_or("Retained operation missing")?["id"] == before
            && fs::read_to_string(late)? == "replacement",
        "Restart replayed destructive confirmation",
    )?;
    Ok(())
}
fn documents(envs: &Environment) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let trash = Path::new(envs.get("XDG_DATA_HOME").ok_or("Data home missing")?).join("Trash");
    for folder in [&trash, &trash.join("files"), &trash.join("info")] {
        fs::create_dir_all(folder)?;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    let home = PathBuf::from(envs.get("HOME").ok_or("HOME missing")?);
    let first = trash_item(&trash, &home, "Literal # é.txt")?;
    let second = trash_item(&trash, &home, "Second.txt")?;
    Ok((trash, home, first, second))
}
struct Prepared {
    fixture: Fixture,
    runtime: PathBuf,
    repo: PathBuf,
    trash: PathBuf,
    home: PathBuf,
    first: PathBuf,
    second: PathBuf,
}
fn prepare(options: &Options) -> Result<Prepared> {
    fs::create_dir(&options.output)?;
    let (mut envs, runtime) = environment(options)?;
    let repo = env::current_dir()?;
    let assets = options.output.join("assets");
    copy_tree(&repo.join("res/lumen-desktop"), &assets)?;
    let (trash, home, first, second) = documents(&envs)?;
    let qml = appearance(options, &assets, &mut envs)?;
    let fixture = Fixture {
        envs,
        qml,
        out: options.output.clone(),
    };
    Ok(Prepared {
        fixture,
        runtime,
        repo,
        trash,
        home,
        first,
        second,
    })
}
