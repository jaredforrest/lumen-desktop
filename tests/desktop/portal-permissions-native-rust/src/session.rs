use super::*;
#[path = "../../fixture-support/controls/arguments.rs"]
mod cli;

pub(super) fn options() -> Result<Options> {
    let mut provider = None;
    let common = cli::parse(
        env::args_os().skip(1),
        "Unknown permission fixture option",
        &mut [cli::Extra {
            name: "--provider",
            missing: "Missing provider",
            path: &mut provider,
        }],
    )?;
    Ok(Options {
        launcher: common.launcher,
        sway: common.sway,
        pointer_tool: common.pointer_tool,
        provider: provider.ok_or("--provider required")?,

        output: common.output,
        assets: common.assets,
        effects: common.effects,
        inside: common.inside,
    })
}
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("permission")
}
