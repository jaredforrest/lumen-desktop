use super::{BTreeMap, Result, Workflow, fail};

pub(super) struct Arguments {
    pub(super) values: BTreeMap<String, String>,
    pub(super) effects: bool,
    pub(super) trace_wayland: bool,
    pub(super) inside: bool,
    pub(super) workflow: Workflow,
}

impl Arguments {
    pub(super) fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut values = BTreeMap::new();
        let mut effects = false;
        let mut trace_wayland = false;
        let mut inside = false;
        let mut workflow = Workflow::Basic;
        let mut iter = args.into_iter();
        while let Some(key) = iter.next() {
            match key.as_str() {
                "--effects" => effects = true,
                "--trace-wayland" => trace_wayland = true,
                "--inside" => inside = true,
                "--workflow" => {
                    workflow = Workflow::parse(&iter.next().ok_or("--workflow value")?)?
                }
                "--browser"
                | "--launcher"
                | "--sway"
                | "--pointer-tool"
                | "--keyboard-tool"
                | "--font-directory"
                | "--at-spi-prefix"
                | "--software-driver"
                | "--portal-tools"
                | "--gtk-theme-directory"
                | "--output" => {
                    values.insert(key, iter.next().ok_or("option value")?);
                }
                _ => return Err(fail(format!("Unknown browser option: {key}"))),
            }
        }
        Ok(Self {
            values,
            effects,
            trace_wayland,
            inside,
            workflow,
        })
    }
}
