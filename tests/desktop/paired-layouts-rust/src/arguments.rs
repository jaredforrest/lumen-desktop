use super::*;

#[derive(Default)]
struct Arguments {
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    constraint: Option<PathBuf>,
    state: Option<PathBuf>,
    output: Option<PathBuf>,
    private: Option<PathBuf>,
    effects: bool,
    divider_only: bool,
    scratchpad_only: bool,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        let (field, missing) = match arg.to_str() {
            Some("--sway") => (&mut self.sway, "Missing Sway"),
            Some("--pointer") => (&mut self.pointer, "Missing pointer"),
            Some("--keyboard") => (&mut self.keyboard, "Missing keyboard"),
            Some("--constraint-client") => (&mut self.constraint, "Missing constraint client"),
            _ => return self.switch(arg, args),
        };
        *field = Some(PathBuf::from(args.next().ok_or(missing)?));
        Ok(())
    }
    fn switch(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--state-bin") => {
                self.state = Some(PathBuf::from(
                    args.next().ok_or("Missing desktop state binary")?,
                ))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--private") => {
                self.private = Some(PathBuf::from(args.next().ok_or("Missing private runtime")?))
            }
            Some("--effects") => self.effects = true,
            Some("--divider-only") => self.divider_only = true,
            Some("--scratchpad-only") => self.scratchpad_only = true,
            _ => return Err(fail("Unknown paired-layouts fixture option")),
        }
        Ok(())
    }
}

pub(super) fn options() -> Result<Options> {
    let mut flags = Arguments {
        ..Arguments::default()
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        flags.apply(arg, &mut args)?;
    }
    let Arguments {
        sway,
        pointer,
        keyboard,
        constraint,
        state,
        output,
        private,
        effects,
        divider_only,
        scratchpad_only,
    } = flags;
    Ok(Options {
        sway: sway.ok_or("--sway required")?,
        pointer: pointer.ok_or("--pointer required")?,
        keyboard: keyboard.ok_or("--keyboard required")?,
        constraint: constraint.ok_or("--constraint-client required")?,
        state: state.ok_or("--state-bin required")?,
        output: output.ok_or("--output required")?,
        private,
        effects,
        divider_only,
        scratchpad_only,
    })
}
