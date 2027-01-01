use super::*;
#[path = "../../fixture-support/controls/arguments.rs"]
mod cli;

pub(super) fn options() -> Result<Options> {
    let common = cli::parse(
        env::args_os().skip(1),
        "Unknown text-sizing fixture option",
        &mut [],
    )?;
    Ok(Options {
        launcher: common.launcher,
        sway: common.sway,
        pointer_tool: common.pointer_tool,

        output: common.output,
        assets: common.assets,
        effects: common.effects,
        inside: common.inside,
    })
}
