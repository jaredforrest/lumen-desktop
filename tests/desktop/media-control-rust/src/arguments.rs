use super::*;
#[path = "../../fixture-support/controls/arguments.rs"]
mod cli;

pub(super) fn options() -> Result<Options> {
    let mut provider = None;
    let mut atspi = None;
    let common = cli::parse(
        env::args_os().skip(1),
        "Unknown media-control fixture option",
        &mut [
            cli::Extra {
                name: "--provider",
                missing: "Missing provider",
                path: &mut provider,
            },
            cli::Extra {
                name: "--atspi",
                missing: "Missing AT-SPI runtime",
                path: &mut atspi,
            },
        ],
    )?;
    Ok(Options {
        launcher: common.launcher,
        sway: common.sway,
        pointer_tool: common.pointer_tool,
        provider: provider.ok_or("--provider required")?,
        atspi: atspi.ok_or("--atspi required")?,

        output: common.output,
        assets: common.assets,
        effects: common.effects,
        inside: common.inside,
    })
}
