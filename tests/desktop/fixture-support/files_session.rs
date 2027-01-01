//! Private Files input sessions shared by layout and batch rename.
use super::*;
use std::{error::Error, os::unix::process::CommandExt, process::Stdio};
pub(super) type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub(super) fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub(super) fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub(super) fn first_match(folder: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
        }))
}
pub(super) fn first_wayland(folder: &Path) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with("wayland-") && !name.ends_with(".lock")
            })
        }))
}
pub(super) fn nodes<'a>(node: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(node);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node[key].as_array() {
            for child in children {
                nodes(child, found);
            }
        }
    }
}

pub(super) fn private_environment(root: &Path) -> BTreeMap<String, String> {
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    values.insert("HOME".into(), root.display().to_string());
    values.insert("XDG_RUNTIME_DIR".into(), root.display().to_string());
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        values.insert(
            format!("XDG_{name}_HOME"),
            root.join(name.to_lowercase()).display().to_string(),
        );
    }
    for name in [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "SWAYSOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        values.remove(name);
    }
    values
}
pub(super) fn jobs(
    label: &str,
    runtime: &std::path::Path,
    fixture: &Fixture,
    children: &mut Children,
) -> Result<()> {
    let file_jobs = fixture
        .envs
        .get("LUMEN_FILE_JOBS_BIN")
        .ok_or("File jobs binary missing")?;
    children.launch(
        file_jobs,
        &["serve"],
        &fixture.envs,
        &fixture.out.join("file-jobs.log"),
        false,
    )?;
    wait(label, || {
        Ok(runtime
            .join("lumen-file-operations.sock")
            .exists()
            .then_some(()))
    })?;
    Ok(())
}

pub(super) fn compositor(
    missing_display: &str,
    options: &Options,
    runtime: &std::path::Path,
    fixture: &mut Fixture,
    children: &mut Children,
) -> Result<()> {
    let config = fixture.out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x900\nxwayland disable\nfor_window [all] floating enable, border pixel 0\n",
    )?;
    children.launch(
        options.sway.to_str().ok_or("Sway path invalid")?,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Config path invalid")?,
        ],
        &fixture.envs,
        &fixture.out.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway socket", || first_match(runtime, "sway-ipc"))?;
    let display = wait("Wayland display", || first_wayland(runtime))?;
    fixture
        .envs
        .insert("SWAYSOCK".into(), socket.display().to_string());
    fixture.envs.insert(
        "WAYLAND_DISPLAY".into(),
        display
            .file_name()
            .ok_or(missing_display)?
            .to_string_lossy()
            .into_owned(),
    );
    Ok(())
}

impl Children {
    pub(super) fn spawn_logged(
        &mut self,
        program: &str,
        args: &[&str],
        envs: &BTreeMap<String, String>,
        stream: File,
        interactive: bool,
    ) -> Result<usize> {
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(envs)
            .process_group(0)
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::from(stream.try_clone()?))
            .stderr(Stdio::from(stream))
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
}
