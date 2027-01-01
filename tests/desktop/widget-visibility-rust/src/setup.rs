use super::*;
#[path = "../../fixture-support/controls/appearance.rs"]
mod appearance;
#[path = "../../fixture-support/controls/headless.rs"]
mod headless;
#[path = "../../fixture-support/controls/settings.rs"]
mod settings;

pub(super) fn setup(opt: Options) -> Result<Driver> {
    fs::create_dir(&opt.output)?;
    let (mut vars, runtime) = environment(&opt)?;
    appearance::install(&opt, &mut vars, json!({}))?;
    let package = settings::install(&opt, &mut vars, "share/lumen-widget-visibility-fixture")?;
    let bin = calendar(&opt, &mut vars, &package)?;
    preferences(&mut vars, bin)?;
    let qml = opt.output.join("shell.qml");
    fs::copy(package.join("fixture.qml"), &qml)?;
    let out = opt.output.clone();
    Ok(Driver {
        opt,
        vars,
        runtime,
        out,
        qml,
        processes: Vec::new(),
        pointer: None,
    })
}
fn environment(opt: &Options) -> Result<(Environment, PathBuf)> {
    let mut vars = launcher_environment(&opt.launcher)?;
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_HEADLESS_OUTPUTS", "2"),
        ("WLR_RENDERER", if opt.effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if opt.effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
    ] {
        vars.insert(key.into(), value.into());
    }
    headless::configure(&mut vars);
    let runtime = PathBuf::from(
        vars.get("XDG_RUNTIME_DIR")
            .ok_or("Private runtime missing")?,
    );
    Ok((vars, runtime))
}
use super::widgets::*;
