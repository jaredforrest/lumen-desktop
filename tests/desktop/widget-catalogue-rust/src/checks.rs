use super::clock::*;
use super::editor::*;
use super::recovery::*;
use super::*;
pub(super) fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    f.start()?;
    let qml = f.qml.display().to_string();
    let shell = f.launch("quickshell", &["-p", &qml], "shell.log", false)?;
    wait_true("two widget outputs", || {
        Ok(f.state()?["outputs"]
            .as_array()
            .is_some_and(|values| values.len() == 2))
    })?;
    let (document, document_process, identity) = document(&mut f)?;
    input(&mut f)?;
    add_clock(&mut f)?;
    let mut checks = vec!["Actual catalogue click creates one stable instance on both outputs"];
    placement(&mut f, &mut checks)?;
    let shell = recover(&mut f, &mut checks, shell, &qml, (&document, &identity))?;
    let identifier = size(&mut f)?;
    checks.push("Size control updates both surfaces while preserving component identity");
    let shell = restart(&mut f, shell, &qml)?;
    checks.push("Restart restores the exact instance, size and independent positions");
    calendar_checks(&mut f, &mut checks, &identifier)?;
    logs(&mut f)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"final":f.state()?,"scope":"Two private native outputs, synthetic date, \
            real pointer and keyboard; no live accounts/settings"}),
    )?;
    let _ = (shell, document_process);
    Ok(())
}
fn document(f: &mut Fixture) -> Result<(PathBuf, usize, Identity)> {
    let document = f.options.output.join("synthetic-document.txt");
    let doc_bin = env::current_exe()?
        .parent()
        .ok_or("Binary folder")?
        .join("widget-document-client");
    let document_process = f.launch(
        "foot",
        &[
            "--app-id=lumen-recovery-document",
            "--title=Recovery document",
            "-e",
            doc_bin.to_str().ok_or("Document client")?,
            document.to_str().ok_or("Document path")?,
        ],
        "document.log",
        false,
    )?;
    wait_true("editable document", || {
        Ok(node(&f.tree()?, "app_id", "lumen-recovery-document").is_some())
    })?;
    let tree = f.tree()?;
    let original = node(&tree, "app_id", "lumen-recovery-document").ok_or("Missing document")?;
    let identity = (original["id"].clone(), original["pid"].clone());
    f.call(
        "swaymsg",
        &[
            &format!("[con_id={}]", identity.0),
            "move",
            "container",
            "to",
            "workspace",
            "recovery-document",
        ],
    )?;
    Ok((document, document_process, identity))
}
fn input(f: &mut Fixture) -> Result<()> {
    f.call("swaymsg", &["workspace", "1"])?;
    f.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    let pointer = f.options.pointer.display().to_string();
    let pointer_index = f.launch(
        &pointer,
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    f.pointer = Some(pointer_index);
    pause(200);
    Ok(())
}
fn add_clock(f: &mut Fixture) -> Result<()> {
    let (x, y) = local_point(f, "widget-add-clock")?;
    f.click(x, y)?;
    wait_true("clock added to two outputs", || {
        let value = f.state()?;
        Ok(item(&value).is_ok()
            && value["outputs"].as_array().is_some_and(|outputs| {
                outputs.iter().all(|output| {
                    output["items"]
                        .as_array()
                        .is_some_and(|items| items.len() == 1)
                })
            }))
    })?;
    Ok(())
}
fn crash(f: &mut Fixture, shell: usize, qml: &str, saved_before_crash: &Value) -> Result<usize> {
    f.kill(shell);
    f.pointer("r\n")?;
    let shell = f.launch("quickshell", &["-p", qml], "shell-crash-restart.log", false)?;
    wait_true("widget recovered", || {
        Ok(item(&f.state()?)?["id"] == saved_before_crash["id"])
    })?;
    require(
        item(&f.state()?)? == saved_before_crash && card(&f.state()?)?["moving"] == false,
        "Crash persisted preview or changed widget",
    )?;
    Ok(shell)
}
fn restart(f: &mut Fixture, shell: usize, qml: &str) -> Result<usize> {
    f.screenshot(&format!("widgets-{}.png", f.options.theme))?;
    let saved = item(&f.state()?)?.clone();
    f.stop(shell);
    let shell = f.launch("quickshell", &["-p", qml], "shell-restart.log", false)?;
    wait_true("widget graceful restart", || {
        Ok(item(&f.state()?)?["id"] == saved["id"])
    })?;
    require(item(&f.state()?)? == &saved, "Restart changed widget")?;
    Ok(shell)
}
fn placement(f: &mut Fixture, checks: &mut Vec<&'static str>) -> Result<()> {
    activate(f)?;
    checks.push("Clock activation emits exactly one related-content action");
    mask(f)?;
    checks.push("Widget union mask lets desktop background clicks through");
    cancel(f)?;
    checks.push("Pointer preview and Escape do not persist a cancelled placement");
    commit(f)?;
    checks.push("Pointer release saves only the touched display without recreating the widget");
    keyboard(f)?;
    checks.push("Keyboard move previews cancel or commit against the same captured instance");
    Ok(())
}
fn recover(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    shell: usize,
    qml: &str,
    (document, identity): (&Path, &Identity),
) -> Result<usize> {
    let saved_before_crash = preview(f)?;
    let shell = crash(f, shell, qml, &saved_before_crash)?;
    editable(f, document, identity)?;
    recovered(f)?;
    checks.push("SIGKILL during held native movement preserves committed layout, surviving editable document identity, \
        click-through and one fresh activation");
    Ok(shell)
}
fn calendar_checks(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    identifier: &str,
) -> Result<()> {
    remove(f, identifier)?;
    checks.push("Removing the last instance preserves an explicitly empty layout");
    calendar(f, identifier)?;
    checks.push("Calendar can be added after an explicitly empty layout with a fresh identity");
    calendar_activation(f)?;
    checks.push(
        "Calendar related-content pointer and keyboard activation each dispatch exactly once",
    );
    traversal(f)?;
    checks.push("Keyboard traversal reveals controls below the widget editor viewport");
    Ok(())
}
