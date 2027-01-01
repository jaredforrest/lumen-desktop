use super::*;
#[path = "../../fixture-support/widgets/calendar_install.rs"]
mod install;
pub(super) fn calendar(opt: &Options, vars: &mut Environment, package: &Path) -> Result<PathBuf> {
    install::mirror(opt, vars, package)?;
    let bin = install::provider(opt, vars)?;
    vars.insert("GLOBAL_MENU_ENABLED".into(), "1".into());
    vars.insert(
        "LUMEN_COMPOSITOR_EFFECTS".into(),
        if opt.effects { "1" } else { "0" }.into(),
    );
    vars.insert(
        "LUMEN_MENU_BRIDGE".into(),
        vars.get("GLOBAL_MENU_BRIDGE")
            .ok_or("Menu bridge missing")?
            .clone(),
    );
    Ok(bin)
}
pub(super) fn preferences(vars: &mut Environment, bin: PathBuf) -> Result<()> {
    let desktop_items: Vec<Value> = ["small", "medium", "large"]
        .iter()
        .map(|size| {
            json!({
                "id":format!("calendar-{size}"),"type":"calendar","size":size,
                "style":"month","output":"HEADLESS-1","positions":{}
            })
        })
        .chain(["small", "medium", "large"].iter().map(|size| {
            json!({
                "id":format!("clock-{size}"),"type":"clock","size":size,
                "style":"month","hourCycle":"24","output":"HEADLESS-2","positions":{}
            })
        }))
        .collect();
    let preferences = json!({
        "desktopVisible":true,"desktopColor":"auto","reduceTransparency":false,
        "desktopItems":desktop_items
    });
    let state_home = PathBuf::from(vars.get("XDG_STATE_HOME").ok_or("State home missing")?);
    let widget_settings = state_home.join("lumen-desktop/session/notification-centre.json");
    fs::create_dir_all(
        widget_settings
            .parent()
            .ok_or("Widget settings parent missing")?,
    )?;
    save_json(&widget_settings, &preferences)?;
    install::prepend(vars, &bin)
}
