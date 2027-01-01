use super::*;
#[path = "../../fixture-support/controls/arguments.rs"]
mod cli;

pub(super) fn options() -> Result<Options> {
    let mut calendar_runtime = None;
    let common = cli::parse(
        env::args_os().skip(1),
        "Unknown calendar-widget fixture option",
        &mut [cli::Extra {
            name: "--calendar-runtime",
            missing: "Missing calendar runtime",
            path: &mut calendar_runtime,
        }],
    )?;
    Ok(Options {
        launcher: common.launcher,
        sway: common.sway,
        pointer_tool: common.pointer_tool,
        calendar_runtime: calendar_runtime.ok_or("--calendar-runtime required")?,

        output: common.output,
        assets: common.assets,
        effects: common.effects,
        inside: common.inside,
    })
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("widget-visibility")
}
