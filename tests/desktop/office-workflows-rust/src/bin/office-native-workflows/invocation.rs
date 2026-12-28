use super::*;
fn append_probes(cmd: &mut Command, options: &Options) {
    if options.effects {
        cmd.arg("--effects");
    }
    if options.close_probe {
        cmd.arg("--close-probe");
    }
    if options.new_saveas {
        cmd.arg("--new-saveas");
    }
    if options.picker_ownership {
        cmd.arg("--picker-ownership");
    }
    if options.copy_export_probe {
        cmd.arg("--copy-export-probe")
            .arg("--copy-export-format")
            .arg(&options.copy_export_format);
    }
    if options.history_probe {
        cmd.arg("--history-probe");
    }
    if let Some(path) = &options.at_spi_prefix {
        cmd.arg("--at-spi-prefix").arg(path);
    }
    if options.document_probe {
        cmd.arg("--document-probe");
    }
    if options.pdf_output {
        cmd.arg("--pdf-output");
    }
    if let Some(path) = &options.dialog_tools {
        cmd.arg("--dialog-tools").arg(path);
    }
    if let Some(path) = &options.pdf_viewer {
        cmd.arg("--pdf-viewer").arg(path);
    }
    if let Some(path) = &options.xdg_tools {
        cmd.arg("--xdg-tools").arg(path);
    }
    if let Some(path) = &options.mime_data {
        cmd.arg("--mime-data").arg(path);
    }
    if let Some(path) = &options.pdf_tools {
        cmd.arg("--pdf-tools").arg(path);
    }
}
fn append_paths(cmd: &mut Command, options: &Options, profiles_json: String, sha: String) {
    for (key, value) in [
        ("--writer", options.writer.display().to_string()),
        ("--sheet", options.sheet.display().to_string()),
        ("--slides", options.slides.display().to_string()),
        (
            "--software-driver",
            options.software_driver.display().to_string(),
        ),
        ("--sway", options.sway.display().to_string()),
        (
            "--keyboard-tool",
            options.keyboard_tool.display().to_string(),
        ),
        ("--pointer-tool", options.pointer_tool.display().to_string()),
        ("--app", options.app.clone()),
        (
            "--writer-close-outcome",
            options.writer_close_outcome.clone(),
        ),
        ("--profiles-json", profiles_json),
        ("--source-sha", sha),
        ("--output", "/artifacts".into()),
    ] {
        cmd.arg(key).arg(value);
    }
}
pub(super) fn command(
    options: &Options,
    current: &Path,
    profiles_json: String,
    sha: String,
) -> Result<Command> {
    let executable = if current.starts_with(&options.source) {
        Path::new("/source").join(current.strip_prefix(&options.source)?)
    } else {
        current.to_path_buf()
    };
    let boundary = env::var_os("PATH")
        .and_then(|value| {
            env::split_paths(&value)
                .map(|dir| dir.join("lumen-application-isolation"))
                .find(|path| path.is_file())
        })
        .ok_or("Pinned Rust application isolation launcher required")?;
    let mut cmd = Command::new(boundary);
    cmd.arg("run")
        .arg("--source")
        .arg(&options.source)
        .arg("--output")
        .arg(&options.output);
    if options.effects {
        cmd.arg("--software-graphics");
    }
    cmd.arg("--").arg(executable).arg("--inside");
    append_paths(&mut cmd, &options, profiles_json, sha);
    append_probes(&mut cmd, &options);
    if !options.sheet_close_outcome.is_empty() {
        cmd.arg("--sheet-close-outcome")
            .arg(&options.sheet_close_outcome);
    }
    if !options.slides_close_outcome.is_empty() {
        cmd.arg("--slides-close-outcome")
            .arg(&options.slides_close_outcome);
    }
    Ok(cmd)
}
