use super::{
    Result, Value, app_focus_command, focus_command, option_value, swaymsg, titles,
    validate_options, visibility_command,
};
struct Activation<'a> {
    app: &'a str,
    action: Option<&'a str>,
    app_action: Option<&'a str>,
    previous_app: Option<&'a str>,
    previous_title: &'a str,
    no_switch: bool,
}
pub(super) fn activate(args: &[String]) -> Result<()> {
    if args.len() < 2 {
        return Err("expected an application identity and window title".into());
    }
    validate_options(args)?;
    let (app, title) = (&args[0], &args[1]);
    let action = option_value(args, "--action")?;
    let activate = option_value(args, "--activate-titles")?;
    let app_action = option_value(args, "--app-action")?;
    let previous_app = option_value(args, "--previous-app")?;
    let previous_title = option_value(args, "--previous-title")?.unwrap_or("");
    let no_switch = args.iter().any(|arg| arg == "--no-switch-space");
    let tree = swaymsg(&["-t", "get_tree", "-r"])?;
    let command = if let Some(raw) = activate {
        Activation {
            app,
            action,
            app_action,
            previous_app,
            previous_title,
            no_switch,
        }
        .command(&tree, raw)?
    } else {
        if app_action.is_some() || previous_app.is_some() {
            return Err("Application actions require an application window list".into());
        }
        focus_command(&tree, app, title, action)?
    };
    submit(command)
}
fn submit(command: Option<String>) -> Result<()> {
    if let Some(command) = command {
        let reply = swaymsg(&["-r", &command])?;
        if !reply.as_array().is_some_and(|items| {
            !items.is_empty() && items.iter().all(|item| item["success"] == true)
        }) {
            return Err("The window manager rejected the focus request".into());
        }
    }
    Ok(())
}
impl Activation<'_> {
    fn command(self, tree: &Value, raw: &str) -> Result<Option<String>> {
        let Self {
            app,
            action,
            app_action,
            previous_app,
            previous_title,
            no_switch,
        } = self;
        if action.is_some() {
            return Err("Application activation cannot be combined with a window action".into());
        }
        let titles = titles(&serde_json::from_str::<Value>(raw).map_err(|e| e.to_string())?)?;
        Ok(if let Some(app_action) = app_action {
            let hide = visibility_command(tree, app, &titles, app_action)?;
            let focus = if app_action == "hide-others" {
                app_focus_command(tree, app, &titles, !no_switch)?
            } else if let Some(previous_app) = previous_app {
                app_focus_command(
                    tree,
                    previous_app,
                    &[previous_title.to_string()],
                    !no_switch,
                )?
            } else {
                None
            };
            match (hide, focus) {
                (Some(a), Some(b)) => Some(format!("{a}; {b}")),
                (Some(a), None) | (None, Some(a)) => Some(a),
                _ => None,
            }
        } else {
            app_focus_command(tree, app, &titles, !no_switch)?
        })
    }
}
