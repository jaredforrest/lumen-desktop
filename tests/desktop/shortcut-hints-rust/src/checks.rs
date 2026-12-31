use super::dispatch::*;
use super::environment::*;
use super::epoch::*;
use super::rebind::*;
use super::startup::*;
use super::*;
pub(super) fn inner(options: &Options) -> Result<()> {
    let mut session = start(options)?;
    let mut checks = session.verify(options)?;
    let Session {
        mut envs,
        config,
        registry,
        children,
        id,
        pid,
        ..
    } = session;
    let (restored, prior, previous_runtime, old_record) =
        previous(options, &registry, &config, &envs)?;
    drop(children);
    let (second_runtime, second) = replacement(options, &previous_runtime, &config, &mut envs)?;
    epoch(
        options,
        &restored,
        &prior,
        &second_runtime,
        &previous_runtime,
        old_record,
        &envs,
    )?;
    recover(&restored, &envs)?;
    drop(second);
    checks.push("A real second compositor rejects the previous session record by observed socket/process epoch");
    renderer(options)?;
    report(options, &envs, &checks, id, pid)?;
    Ok(())
}
fn renderer(options: &Options) -> Result<()> {
    if options.effects && options.software_driver.is_some() {
        let log = fs::read_to_string(options.output.join("sway.log"))?
            + &fs::read_to_string(options.output.join("sway-session2.log"))?;
        let observed = log
            .lines()
            .filter(|line| {
                let text = line.to_lowercase();
                text.contains("renderer")
                    && (text.contains("llvmpipe") || text.contains("softpipe"))
            })
            .collect::<Vec<_>>();
        require(
            !observed.is_empty(),
            "Effects renderer was not observed as software",
        )?;
        fs::write(
            options.output.join("renderer.json"),
            serde_json::to_vec_pretty(
                &json!({"software":true,"driver":options.software_driver,"observedRendererLines":observed}),
            )?,
        )?;
    }
    Ok(())
}
fn report(options: &Options, envs: &Environment, checks: &[&str], id: u64, pid: u64) -> Result<()> {
    let source_revision = if let Some(revision) = &options.source_revision {
        revision.clone()
    } else {
        call("git", &["rev-parse", "HEAD"], envs)?
    };
    fs::write(
        options.output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"checks":checks,"target":[id,pid],"source":source_revision,
                        "fixture":options.fixtures})
            )?
        ),
    )?;
    println!("PASS shortcut hints, physical dispatch, rebind and owned menu");
    Ok(())
}
struct Session {
    envs: Environment,
    config: PathBuf,
    registry: PathBuf,
    before: Value,
    children: Children,
    shell_pid: u32,
    id: u64,
    pid: u64,
}
fn start(options: &Options) -> Result<Session> {
    let mut envs = environment(options)?;
    graphics(options, &mut envs)?;
    let (source, assets) = isolate(options, &envs)?;
    scene(&source, &assets, &envs)?;
    let config = options.output.join("sway.conf");
    let registry = Path::new(envs.get("XDG_CONFIG_HOME").ok_or("Config home missing")?)
        .join("lumen-desktop/shortcuts.json");
    fs::create_dir_all(registry.parent().ok_or("Registry parent missing")?)?;
    let before = install("default", options, &registry, &config)?;
    let mut children = Children(Vec::new());
    compositor(options, &config, &mut children, &mut envs)?;
    let shell_pid = shell(options, &source, &mut children, &envs)?;
    let (id, pid) = client(options, &mut children, &envs)?;
    Ok(Session {
        envs,
        config,
        registry,
        before,
        children,
        shell_pid,
        id,
        pid,
    })
}
impl Session {
    fn verify(&mut self, options: &Options) -> Result<Vec<&'static str>> {
        let Self {
            envs,
            registry,
            config,
            before,
            children,
            id,
            shell_pid,
            pid,
        } = self;
        let (id, shell_pid, pid) = (*id, *shell_pid, *pid);
        let mut checks = Vec::new();
        focus(id, shell_pid, envs)?;
        let mut keyboard = Keyboard::start(options, children, envs)?;
        hint(options, shell_pid, envs)?;
        dispatch(&mut keyboard, children, envs)?;
        checks.push("Actual module default registry hint and physical configured dispatch agree");
        let (default_runtime, old_configuration, after, valid_rebound_configuration) =
            export(options, before, registry, config, envs)?;
        let invalid = invalid_reload(old_configuration, config, &after, before, envs)?;
        old_binding(id, shell_pid, &mut keyboard, children, envs)?;
        reload(
            options,
            &invalid,
            &default_runtime,
            config,
            valid_rebound_configuration,
            envs,
            &after,
        )?;
        checks.push("Export-only and parse-error configurations remain unconfirmed; actual valid reload publishes \
            matching runtime generation");
        rebound(shell_pid, id, &mut keyboard, children, envs)?;
        require(
            before["dispatch"]["Mod4+Control+f"] == after["dispatch"]["Mod4+Control+x"],
            "Rebound command changed target",
        )?;
        checks.push("Consumer moved exact dispatch command; old key is inert and new key toggles exact native window");
        menu(options, id, shell_pid, &mut keyboard, children, envs)?;
        checks.push(
            "Actual owned Window menu renders the rebound hint and Escape restores normal input",
        );
        invalid_metadata(registry, envs, shell_pid, id, pid)?;
        checks.push("Invalid registry cannot retain a stale hint or retarget a native window");
        Ok(checks)
    }
}
