use super::*;
pub(super) fn install(
    name: &str,
    options: &Options,
    registry: &Path,
    config: &Path,
) -> Result<Value> {
    let bundle: Value =
        serde_json::from_slice(&fs::read(options.fixtures.join(format!("{name}.json")))?)?;
    let source = Path::new(
        bundle["registry"]
            .as_str()
            .ok_or("Shortcut bundle lost registry")?,
    );
    let temporary = registry.with_extension("new");
    fs::write(&temporary, fs::read(source)?)?;
    fs::rename(&temporary, registry)?;
    let editor = registry.with_file_name("shortcut-editor.json");
    let next = editor.with_extension("new");
    fs::write(
        &next,
        fs::read(bundle["editor"].as_str().ok_or("Editor catalog")?)?,
    )?;
    fs::rename(next, editor)?;
    let chord = if name == "default" {
        "Mod4+Control+f"
    } else {
        "Mod4+Control+x"
    };
    let dispatch = bundle["dispatch"][chord]
        .as_str()
        .ok_or("Shortcut dispatch missing")?;
    require(
        dispatch.starts_with("exec /nix/store/")
            && dispatch.ends_with("/bin/swaymsg fullscreen toggle"),
        "Shortcut dispatch escaped pinned store",
    )?;
    fs::write(
        config,
        format!(
            "output HEADLESS-1 resolution 1280x900\nseat seat0 fallback true\nxwayland disable\nfocus_follows_mouse \
                no\nfor_window [all] floating enable\nbindsym {chord} {dispatch}\nexec_always --no-startup-id {}\n",
            bundle["runtimeCommand"]
                .as_str()
                .ok_or("Module runtime witness command missing")?
        ),
    )?;
    Ok(bundle)
}
pub(super) fn runtime_witness(bundle: &Value, envs: &BTreeMap<String, String>) -> Result<Value> {
    let command = bundle["runtimeCommand"]
        .as_str()
        .ok_or("Runtime command")?
        .split_whitespace()
        .next()
        .ok_or("Runtime command")?;
    require(
        command.starts_with("/nix/store/")
            && command.ends_with("/bin/lumen-shortcut-runtime-witness"),
        "Unexpected runtime observer",
    )?;
    let output = Command::new(command)
        .args(["--check", bundle["registry"].as_str().ok_or("Registry")?])
        .env_clear()
        .envs(envs)
        .output()?;
    Ok(
        json!({"confirmed":output.status.success(),"result":serde_json::from_slice::<Value>(&output.stdout).unwrap_or(
                    Value::Null),"diagnostic":String::from_utf8_lossy(&output.stderr)}),
    )
}
pub(super) fn tree_nodes<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                tree_nodes(child, found);
            }
        }
    }
}
pub(super) fn window(envs: &BTreeMap<String, String>) -> Result<Option<Value>> {
    let tree: Value = serde_json::from_str(&call("swaymsg", &["-r", "-t", "get_tree"], envs)?)?;
    let mut nodes = Vec::new();
    tree_nodes(&tree, &mut nodes);
    Ok(nodes
        .into_iter()
        .find(|node| node["app_id"] == "lumen-shortcut-fixture")
        .cloned())
}
pub(super) fn audit(shell: u32, command: &str, envs: &BTreeMap<String, String>) -> Result<String> {
    call(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &shell.to_string(),
            "call",
            "shortcutAudit",
            command,
        ],
        envs,
    )
}
pub(super) fn state(shell: u32, envs: &BTreeMap<String, String>) -> Result<Value> {
    Ok(serde_json::from_str(&audit(shell, "status", envs)?)?)
}
impl Keyboard {
    pub(super) fn start(
        options: &Options,
        children: &mut Children,
        envs: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let tool = fs::canonicalize(&options.keyboard)?;
        require(
            tool.starts_with("/nix/store"),
            "Immutable physical keyboard required",
        )?;
        let log = options.output.join("keyboard-seat.log");
        let stream = File::create(&log)?;
        let child = Command::new(tool)
            .env_clear()
            .envs(envs)
            .env("LUMEN_TEST_LAYOUT", "us")
            .stdin(Stdio::piped())
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .process_group(0)
            .spawn()?;
        let index = children.0.len();
        children.0.push(child);
        let mut keyboard = Self {
            index,
            log,
            serial: 0,
        };
        keyboard.ack(children, "ready")?;
        keyboard.event(children, 'm', 0, 0)?;
        Ok(keyboard)
    }
    fn ack(&self, children: &mut Children, expected: &str) -> Result<()> {
        wait("owned physical keyboard roundtrip", || {
            let bytes = fs::read(&self.log)?;
            require(bytes.len() < 16384, "Keyboard transcript bound")?;
            require(
                children.0[self.index].try_wait()?.is_none(),
                "Owned keyboard exited before acknowledgement",
            )?;
            Ok(std::str::from_utf8(&bytes)?
                .lines()
                .any(|line| line == expected)
                .then_some(()))
        })
    }
    fn event(&mut self, children: &mut Children, op: char, value: u32, pressed: u32) -> Result<()> {
        self.serial += 1;
        let input = children.0[self.index]
            .stdin
            .as_mut()
            .ok_or("Keyboard stdin")?;
        writeln!(input, "{op} {} {value} {pressed}", self.serial)?;
        input.flush()?;
        self.ack(children, &format!("ack {}", self.serial))
    }
    pub(super) fn key(&mut self, children: &mut Children, key: &str) -> Result<()> {
        let code = match key {
            "f" => 33,
            "x" => 45,
            "Escape" => 1,
            _ => return Err(fail("Unsupported exact fixture key")),
        };
        if key != "Escape" {
            self.event(children, 'm', 68, 0)?;
        }
        self.event(children, 'k', code, 1)?;
        self.event(children, 'k', code, 0)?;
        self.event(children, 'm', 0, 0)
    }
}
pub(super) fn focus(id: u64, shell: u32, envs: &BTreeMap<String, String>) -> Result<()> {
    call("swaymsg", &[&format!("[con_id={id}] focus")], envs)?;
    wait("owned native focus", || {
        Ok((state(shell, envs)?["active"] == "Shortcut Fixture").then_some(()))
    })
}
