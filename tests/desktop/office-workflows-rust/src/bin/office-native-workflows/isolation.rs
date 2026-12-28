use super::*;
fn pin(options: &mut Options) -> Result<()> {
    // The namespace exposes the immutable store, not caller artifact aliases.
    // Retain resolved paths rather than only checking their referents.
    for binary in [
        &mut options.writer,
        &mut options.sheet,
        &mut options.slides,
        &mut options.sway,
        &mut options.keyboard_tool,
        &mut options.pointer_tool,
    ] {
        *binary = executable(binary)?;
    }
    options.software_driver = immutable_input(&options.software_driver, true)?;
    if let Some(path) = &mut options.pdf_viewer {
        *path = executable(path)?;
    }
    if let Some(path) = &mut options.dialog_tools {
        *path = immutable_input(path, false)?;
    }
    for directory in [
        &mut options.at_spi_prefix,
        &mut options.xdg_tools,
        &mut options.mime_data,
        &mut options.pdf_tools,
    ]
    .into_iter()
    .flatten()
    {
        *directory = immutable_input(directory, true)?;
    }
    Ok(())
}
fn provenance(options: &Options) -> Result<(String, String)> {
    let policies = Command::new("nix")
        .args(["eval", "--json", "--file"])
        .arg(options.source.join("config/application-profiles.nix"))
        .output()?;
    ensure(
        policies.status.success(),
        "Application profiles failed to evaluate",
    )?;
    let profiles_json = String::from_utf8(policies.stdout)?.trim().to_owned();
    let git = Command::new("git")
        .arg("-C")
        .arg(&options.source)
        .args(["rev-parse", "HEAD"])
        .output()?;
    ensure(git.status.success(), "Git source revision unavailable")?;
    let sha = String::from_utf8(git.stdout)?.trim().to_owned();
    Ok((profiles_json, sha))
}
use super::invocation::command;
pub(super) fn outer(mut options: Options) -> Result<()> {
    fs::create_dir(&options.output)?;
    fs::set_permissions(&options.output, fs::Permissions::from_mode(0o700))?;
    options.source = options.source.canonicalize()?;
    pin(&mut options)?;
    let (profiles_json, sha) = provenance(&options)?;
    let current = env::current_exe()?;
    let mut cmd = command(&options, &current, profiles_json, sha)?;
    let frozen = lumen_application_isolation::provenance::FrozenSource::new(
        &options.source,
        &options
            .source
            .join("tests/desktop/office-workflows-rust/src/bin/office-native-workflows.rs"),
        &[
            current.clone(),
            options.writer.clone(),
            options.sheet.clone(),
            options.slides.clone(),
            options.sway.clone(),
            options.keyboard_tool.clone(),
            options.pointer_tool.clone(),
        ],
    )
    .map_err(|error| fail(error.to_string()))?;
    let status = cmd.status();
    frozen
        .finish(
            &options.output,
            status
                .as_ref()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(1),
        )
        .map_err(|error| fail(error.to_string()))?;
    save(
        &options.output.join("immutable-inputs.json"),
        &json!({
            "writer":options.writer,"sheet":options.sheet,"slides":options.slides,
            "sway":options.sway,"keyboard":options.keyboard_tool,"pointer":options.pointer_tool,
            "softwareDriver":options.software_driver,"dialogTools":options.dialog_tools,
            "atSpiPrefix":options.at_spi_prefix,"pdfViewer":options.pdf_viewer,
            "xdgTools":options.xdg_tools,"mimeData":options.mime_data,"pdfTools":options.pdf_tools
        }),
    )?;

    let status = status?;
    ensure(
        status.success(),
        format!("Native office workflow failed: {status}"),
    )
}
