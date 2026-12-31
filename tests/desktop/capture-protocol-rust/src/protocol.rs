use super::*;

fn run(
    program: &Path,
    args: &[&str],
    input: Option<&str>,
    extra: &[(&str, &Path)],
) -> Result<String> {
    let mut command = Command::new("timeout");
    command.arg("4s").arg(program).args(args);
    command.env("PIPEWIRE_REMOTE", "capture-fixture");
    command.env(
        "PIPEWIRE_RUNTIME_DIR",
        env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?,
    );
    for (key, value) in extra {
        command.env(key, value);
    }
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(value) = input {
        child
            .stdin
            .take()
            .ok_or("Missing stdin")?
            .write_all(value.as_bytes())?;
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
fn graph(options: &Options) -> Result<Value> {
    Ok(serde_json::from_str(&run(
        &options.observer,
        &["graph"],
        None,
        &[("LUMEN_PW_DUMP", &options.pipewire.join("pw-dump"))],
    )?)?)
}
fn describe(options: &Options, graph: &Value) -> Result<Value> {
    Ok(serde_json::from_str(&run(
        &options.observer,
        &["describe"],
        Some(&graph.to_string()),
        &[],
    )?)?)
}
pub(super) fn tool(options: &Options, name: &str, args: &[&str]) -> Result<String> {
    run(&options.pipewire.join(name), args, None, &[])
}

pub(super) fn baseline(options: &Options) -> Result<()> {
    let baseline = describe(options, &graph(options)?)?;
    require(
        baseline["available"] == true && baseline["rows"] == json!([]),
        "Capture existed before synthetic link",
    )?;
    Ok(())
}

pub(super) fn nodes(options: &Options, output: &Path) -> Result<()> {
    tool(
        options,
        "pw-cli",
        &[
            "create-node",
            "adapter",
            "{ factory.name = audiotestsrc node.name = synthetic-source media.class = Audio/Source audio.position = [ \
                MONO ] adapter.auto-port-config = { mode = dsp monitor = false position = preserve } object.linger \
                = true }",
        ],
    )?;
    tool(
        options,
        "pw-cli",
        &[
            "create-node",
            "adapter",
            "{ factory.name = support.null-audio-sink node.name = synthetic-capture media.class = Stream/Input/Audio \
                audio.position = [ MONO ] adapter.auto-port-config = { mode = dsp monitor = false position = preserve \
                } object.linger = true }",
        ],
    )?;
    let nodes = graph(options)?;
    fs::write(
        output.join("created.json"),
        format!("{}\n", serde_json::to_string_pretty(&nodes)?),
    )?;
    let source_id = nodes
        .as_array()
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|node| node["info"]["props"]["node.name"] == "synthetic-source")
        })
        .and_then(|node| node["id"].as_u64())
        .ok_or("Synthetic source missing")?;
    tool(
        options,
        "pw-cli",
        &[
            "set-param",
            &source_id.to_string(),
            "PortConfig",
            "{ direction = Output mode = dsp format = { mediaType = audio mediaSubtype = raw format = F32 rate = 48000 \
                channels = 1 position = [ MONO ] } }",
        ],
    )?;
    Ok(())
}

pub(super) fn linked(options: &Options) -> Result<Value> {
    let active = wait_for("Actual active synthetic capture link", || {
        let state = describe(options, &graph(options)?)?;
        Ok(state["rows"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
            .then_some(state))
    })?;
    require(
        active["rows"]
            .as_array()
            .is_some_and(|rows| rows.len() == 1)
            && active["rows"][0]["kind"] == "audio-input",
        "Expected one audio capture row",
    )?;
    Ok(active)
}

pub(super) fn unlink(options: &Options, source: &str, target: &str) -> Result<Value> {
    tool(options, "pw-link", &["-d", source, target])?;
    let cleared = wait_for("Unlink clears capture observation", || {
        let state = describe(options, &graph(options)?)?;
        Ok((state["rows"] == json!([])).then_some(state))
    })?;
    Ok(cleared)
}
