use super::*;
pub(super) fn start(ctx: &mut Context) -> Result<()> {
    let runtime = ctx.root.0.join("XDG_RUNTIME_DIR");
    start_bus(ctx, &runtime)?;
    start_sway(ctx, &runtime)?;
    check_renderer(ctx)
}
fn start_bus(ctx: &mut Context, runtime: &Path) -> Result<()> {
    let busconf = ctx.root.0.join("bus.conf");
    fs::write(
        &busconf,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            runtime.display()
        ),
    )?;
    let log = File::create(ctx.opt.output.join("bus.log"))?;
    let mut bus = Command::new(option_env!("LUMEN_DBUS_DAEMON").unwrap_or("dbus-daemon"))
        .args([
            "--nofork",
            "--print-address=1",
            &format!("--config-file={}", busconf.display()),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log)
        .process_group(0)
        .spawn()?;
    let address = BufReader::new(bus.stdout.take().ok_or("No private bus output")?)
        .lines()
        .next()
        .ok_or("No private bus address")??;
    need(
        address.starts_with("unix:"),
        "Private D-Bus address invalid",
    )?;
    ctx.children.push(ChildProcess(bus));
    ctx.vars.insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(())
}
fn sway_config(ctx: &Context) -> &'static str {
    if ctx.opt.scenario == "reduced-motion" {
        return "output HEADLESS-1 resolution 1100x800\noutput * bg #29445b solid_color\nfocus_follows_mouse \
            no\nbindsym Mod4+1 workspace number 1\nbindsym Mod4+2 workspace number 2\n";
    }
    if ctx.opt.scenario == "shared-control-typography" {
        "output HEADLESS-1 resolution 900x700 position 0 0\noutput * bg #29445b solid_color\nxwayland disable\nseat \
            seat0 fallback true\nfocus_follows_mouse no\nfor_window [all] floating enable, border normal 1\n"
    } else if ctx.opt.scenario.starts_with("resize-hit-targets") {
        "output HEADLESS-1 resolution 1600x1200 position 0 0 scale 1\noutput HEADLESS-2 resolution 1600x1200 position \
            1600 0 scale 1.5\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
            no\ndefault_floating_border normal 2\nfor_window [all] floating enable\n"
    } else if ctx.opt.scenario.starts_with("owned-") {
        "output HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 1000x800 position 1280 \
            0\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse no\nfloating_modifier Mod4 \
            normal\nfor_window [all] floating enable, border normal 1\n"
    } else if ctx.opt.scenario == "application" || ctx.opt.scenario.starts_with("display") {
        "output HEADLESS-1 resolution 1280x900 position 0 0\noutput HEADLESS-2 resolution 1024x768 position 1280 \
            0\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse no\nfor_window [all] floating enable, \
            border pixel 0\n"
    } else {
        "output HEADLESS-1 resolution 1440x1000 position 0 0\noutput HEADLESS-2 resolution 1280x900 position 1440 \
            0\nseat seat0 fallback true\nfocus_follows_mouse no\nxwayland disable\nfor_window [all] floating enable, \
            border pixel 0\n"
    }
}
fn start_sway(ctx: &mut Context, runtime: &Path) -> Result<()> {
    let config = ctx.root.0.join("sway.conf");
    let source = sway_config(ctx);
    fs::write(&config, source)?;
    let sway = path(&ctx.opt.sway);
    let config_path = path(&config);
    let mut sway_args = vec!["--unsupported-gpu", "-c", config_path.as_str()];
    if ctx.opt.effects {
        sway_args.push("-d");
    }
    ctx.launch(&sway, &sway_args, "sway.log", false)?;
    ctx.vars.insert(
        "SWAYSOCK".into(),
        path(&wait("private compositor", || {
            first(&runtime, "sway-ipc", ".lock")
        })?),
    );
    ctx.vars.insert(
        "WAYLAND_DISPLAY".into(),
        wait("private display", || {
            Ok(first(&runtime, "wayland-", ".lock")?
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())))
        })?,
    );
    Ok(())
}
fn check_renderer(ctx: &Context) -> Result<()> {
    if ctx.opt.effects && ctx.opt.software_driver.is_some() {
        let log = fs::read_to_string(ctx.opt.output.join("sway.log"))?;
        let observed = log
            .lines()
            .filter(|line| {
                let lower = line.to_lowercase();
                lower.contains("renderer")
                    && (lower.contains("llvmpipe") || lower.contains("softpipe"))
            })
            .collect::<Vec<_>>();
        need(
            !observed.is_empty(),
            "Pinned effects renderer did not report an actual software renderer",
        )?;
        save(
            &ctx.opt.output.join("renderer.json"),
            &json!({"software":true,"observedRendererLines":observed,"driver":ctx.opt.software_driver}),
        )?;
    }
    ctx.checked("focus output HEADLESS-1; workspace \"1\"; move workspace to output HEADLESS-1")?;
    Ok(())
}
