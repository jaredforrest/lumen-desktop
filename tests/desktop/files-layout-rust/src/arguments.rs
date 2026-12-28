use super::*;

#[derive(Default)]
struct Arguments {
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    lock_client: Option<PathBuf>,
    effects: bool,
    history: bool,
    selection: bool,
    split_panes: bool,
    views: Vec<String>,
    inside: bool,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut std::iter::Peekable<impl Iterator<Item = std::ffi::OsString>>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--lock-client") => {
                self.lock_client = Some(PathBuf::from(args.next().ok_or("Missing lock client")?))
            }
            _ => self.switch(arg, args)?,
        }
        Ok(())
    }
    fn switch(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut std::iter::Peekable<impl Iterator<Item = std::ffi::OsString>>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--effects") => self.effects = true,
            Some("--history") => self.history = true,
            Some("--selection") => self.selection = true,
            Some("--split-panes") => self.split_panes = true,
            Some("--views") => self.read_views(args)?,
            Some("--inside") => self.inside = true,
            _ => return Err(fail("Unknown Files layout fixture option")),
        }
        Ok(())
    }
}

pub(super) fn options() -> Result<Options> {
    let mut flags = Arguments {
        ..Arguments::default()
    };
    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg) = args.next() {
        flags.apply(arg, &mut args)?;
    }
    let Arguments {
        output,
        launcher,
        sway,
        pointer,
        lock_client,
        effects,
        history,
        selection,
        split_panes,
        views,
        inside,
    } = flags;
    Ok(Options {
        output: output.ok_or("--output required")?,
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer-tool required")?,
        lock_client,
        effects,
        history,
        selection,
        split_panes,
        views,
        inside,
    })
}

impl Arguments {
    fn read_views(
        &mut self,
        args: &mut std::iter::Peekable<impl Iterator<Item = std::ffi::OsString>>,
    ) -> Result<()> {
        while args
            .peek()
            .is_some_and(|value| !value.to_string_lossy().starts_with("--"))
        {
            let mode = args
                .next()
                .ok_or("Missing view")?
                .to_string_lossy()
                .into_owned();
            require(
                ["list", "grid", "gallery", "columns"].contains(&mode.as_str()),
                "Unknown Files view",
            )?;
            self.views.push(mode);
        }
        require(!self.views.is_empty(), "--views requires at least one view")?;
        Ok(())
    }
}
