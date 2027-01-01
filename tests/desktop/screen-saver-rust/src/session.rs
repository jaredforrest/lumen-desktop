use super::*;
#[path = "../../fixture-support/controls/arguments.rs"]
mod cli;

pub(super) fn options() -> Result<Options> {
    let mut lock = None;
    let common = cli::parse(
        env::args_os().skip(1),
        "Unknown screen-saver fixture option",
        &mut [cli::Extra {
            name: "--lock",
            missing: "Missing lock client",
            path: &mut lock,
        }],
    )?;
    Ok(Options {
        launcher: common.launcher,
        sway: common.sway,
        pointer_tool: common.pointer_tool,
        lock: lock.ok_or("--lock required")?,

        output: common.output,
        assets: common.assets,
        effects: common.effects,
        inside: common.inside,
    })
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("screen-saver")
}
