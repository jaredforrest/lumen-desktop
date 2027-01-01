use super::*;

pub(super) fn launch_config(
    opt: Options,
    vars: BTreeMap<String, String>,
    runtime: PathBuf,
    package: PathBuf,
) -> Result<Driver> {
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
