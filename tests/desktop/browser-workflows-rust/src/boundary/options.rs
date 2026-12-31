use super::*;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Workflow {
    NewSave,
    Basic,
    Downloads,
    Permissions,
    Library,
    PageFullscreen,
    Overwrite,
    KeyboardSave,
}
impl Workflow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NewSave => "new-save",
            Self::Basic => "basic",
            Self::Downloads => "downloads",
            Self::Permissions => "permissions",
            Self::Library => "library",
            Self::PageFullscreen => "page-fullscreen",
            Self::Overwrite => "overwrite",
            Self::KeyboardSave => "keyboard-save",
        }
    }
    pub fn parse(value: &str) -> Result<Self> {
        Ok(match value {
            "new-save" => Self::NewSave,
            "basic" => Self::Basic,
            "downloads" => Self::Downloads,
            "permissions" => Self::Permissions,
            "library" => Self::Library,
            "page-fullscreen" => Self::PageFullscreen,
            "overwrite" => Self::Overwrite,
            "keyboard-save" => Self::KeyboardSave,
            _ => return Err(fail("Unknown browser workflow")),
        })
    }
}
pub struct Options {
    pub browser: PathBuf,
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub pointer_tool: PathBuf,
    pub keyboard_tool: PathBuf,
    pub font_directory: PathBuf,
    pub at_spi_prefix: PathBuf,
    pub software_driver: PathBuf,
    pub portal_tools: Option<PathBuf>,
    pub gtk_theme_directory: Option<PathBuf>,
    pub output: PathBuf,
    pub effects: bool,
    pub trace_wayland: bool,
    pub workflow: Workflow,
    pub inside: bool,
}
mod arguments;
use arguments::Arguments;
impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let Arguments {
            mut values,
            effects,
            trace_wayland,
            inside,
            workflow,
        } = Arguments::parse(args)?;
        let mut required = |key: &str, directory: bool| -> Result<PathBuf> {
            immutable(
                Path::new(&values.remove(key).ok_or(format!("{key} required"))?),
                directory,
            )
        };
        let browser = required("--browser", false)?;
        let launcher = required("--launcher", false)?;
        let sway = required("--sway", false)?;
        let pointer_tool = required("--pointer-tool", false)?;
        let keyboard_tool = required("--keyboard-tool", false)?;
        let font_directory = required("--font-directory", true)?;
        let at_spi_prefix = required("--at-spi-prefix", true)?;
        let software_driver = required("--software-driver", true)?;
        let portal_tools = values
            .remove("--portal-tools")
            .map(|v| immutable(Path::new(&v), false))
            .transpose()?;
        let gtk_theme_directory = theme_directory(values.remove("--gtk-theme-directory"))?;
        if matches!(workflow, Workflow::Overwrite | Workflow::KeyboardSave)
            && portal_tools.is_none()
        {
            return Err(fail(
                "Overwrite acceptance requires explicit real portal providers",
            ));
        }
        let output = output_path(values.remove("--output"))?;
        Ok(Self {
            browser,
            launcher,
            sway,
            pointer_tool,
            keyboard_tool,
            font_directory,
            at_spi_prefix,
            software_driver,
            portal_tools,
            gtk_theme_directory,
            output,
            effects,
            trace_wayland,
            workflow,
            inside,
        })
    }
    pub fn dependency_manifest(&self) -> Value {
        json!({"browser":self.browser,"launcher":self.launcher,"sway":self.sway,"pointer_tool":self.pointer_tool,
                "keyboard_tool":self.keyboard_tool,"font_directory":self.font_directory,
                "at_spi_prefix":self.at_spi_prefix,"software_driver":self.software_driver,
                "gtk_theme_directory":self.gtk_theme_directory})
    }
    pub fn child_args(&self) -> Vec<String> {
        let mut args = vec!["--inside".into()];
        for (name, path) in [
            ("browser", &self.browser),
            ("launcher", &self.launcher),
            ("sway", &self.sway),
            ("pointer-tool", &self.pointer_tool),
            ("keyboard-tool", &self.keyboard_tool),
            ("font-directory", &self.font_directory),
            ("at-spi-prefix", &self.at_spi_prefix),
            ("software-driver", &self.software_driver),
        ] {
            args.push(format!("--{name}"));
            args.push(path.display().to_string());
        }
        args.extend([
            "--output".into(),
            "/artifacts".into(),
            "--workflow".into(),
            self.workflow.as_str().into(),
        ]);
        if let Some(path) = &self.portal_tools {
            args.extend(["--portal-tools".into(), path.display().to_string()]);
        }
        if let Some(path) = &self.gtk_theme_directory {
            args.extend(["--gtk-theme-directory".into(), path.display().to_string()]);
        }
        if self.effects {
            args.push("--effects".into());
        }
        if self.trace_wayland {
            args.push("--trace-wayland".into());
        }
        args
    }
}

fn theme_directory(value: Option<String>) -> Result<Option<PathBuf>> {
    let gtk_theme_directory = value.map(|v| immutable(Path::new(&v), true)).transpose()?;
    if let Some(directory) = &gtk_theme_directory {
        let name = directory
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("GTK theme name")?;
        if name.len() > 80
            || !name
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_'))
            || !directory.join("gtk-3.0/gtk.css").is_file()
        {
            return Err(fail("Provide a named immutable GTK 3 theme directory"));
        }
    }
    Ok(gtk_theme_directory)
}

fn output_path(value: Option<String>) -> Result<PathBuf> {
    let output = PathBuf::from(value.ok_or("--output required")?);
    let output = if output.is_absolute() {
        output
    } else {
        env::current_dir()?.join(output)
    };
    Ok(output)
}
