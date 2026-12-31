//! Actual source/layout changes with Settings open and a controlled held gesture.
use super::*;
fn row(id: &str, action: &str, chord: &str, key: &str, modifiers: &[&str]) -> Value {
    json!({"id":id,"action":action,"chord":chord,"scope":"global","appId":"","mode":"default","owner":"desktop",
            "enabled":true,"physical":{"key":key,"modifiers":modifiers,"trigger":"press","device":"*","locked":false,
                "inhibited":false}})
}
pub fn registry(ctx: &Context, rebound: bool) -> Result<()> {
    let switch = if rebound {
        row(
            "fixture.switch",
            "shell.app_switcher",
            "Mod4+F6",
            "f6",
            &["Mod4"],
        )
    } else {
        row(
            "fixture.switch",
            "shell.app_switcher",
            "Mod4+Tab",
            "tab",
            &["Mod4"],
        )
    };
    let plus = row(
        "fixture.plus",
        "window.fill",
        "Control+plus",
        "plus",
        &["Control"],
    );
    let rows = vec![switch, plus];
    let hints=rows.iter().map(|r|json!({"action":r["action"],"scope":"global","appId":"",
                "bindings":[{"id":r["id"],"chord":r["chord"],"physical":r["physical"]}]})).collect::<Vec<_>>();
    let file = Path::new(
        ctx.vars
            .get("XDG_CONFIG_HOME")
            .ok_or("Config root missing")?,
    )
    .join("lumen-desktop/shortcuts.json");
    fs::create_dir_all(file.parent().ok_or("Config parent missing")?)?;
    save(
        &file,
        &json!({"version":1,"valid":true,"bindings":rows,"hints":hints}),
    )
}
fn audit(ctx: &Context, shell: u32, method: &str) -> Result<Value> {
    let output = ctx.named(
        "quickshell",
        &[
            "ipc",
            "--pid",
            &shell.to_string(),
            "call",
            "layoutAudit",
            method,
        ],
    )?;
    Ok(serde_json::from_str(&output)?)
}
pub fn run(
    ctx: &mut Context,
    shell: u32,
    identities: &BTreeMap<String, Value>,
    config: &Path,
    action: &Path,
) -> Result<()> {
    // wtype's idle-only virtual device has no meaningful layout. Select an
    // actual fixed-keymap protocol keyboard before asserting layout authority.
    ctx.vars.insert(
        "LUMEN_TEST_KEYMAP".into(),
        env!("LUMEN_LAYOUT_KEYMAP_US").into(),
    );
    let _initial_us_keyboard = held_keyboard::Held::select_layout(ctx)?;
    startup(ctx)?;
    let before = observe_us(ctx, shell)?;
    let painted_us = paint(ctx, shell)?;
    let commits = painted_us["picker"]["commits"].clone();
    ctx.vars.insert(
        "LUMEN_TEST_KEYMAP".into(),
        env!("LUMEN_LAYOUT_KEYMAP_DE").into(),
    );
    let german_keyboard = held_keyboard::Held::select_layout(ctx)?;
    let german = observe_german(ctx, shell, &before)?;
    verify_change(ctx, &before, &painted_us, &german, commits)?;
    capture(ctx, shell, &painted_us, &german)?;
    ctx.vars.insert(
        "LUMEN_TEST_KEYMAP".into(),
        env!("LUMEN_LAYOUT_KEYMAP_US").into(),
    );
    let _us_keyboard = held_keyboard::Held::select_layout(ctx)?;
    drop(german_keyboard);
    wait("US keyboard restored before held-rebind", || {
        let s = audit(ctx, shell, "status")?;
        Ok((s["keycaps"] == before["keycaps"]).then_some(()))
    })?;
    rebind(ctx, shell, &identities, &config, &action)?;
    save(
        &ctx.opt.output.join("result.json"),
        &json!({"passed":true,"groups":3,"layoutLabelsAndCollision":true,"settingsPainted":true,
                "heldGenerationCancelled":true,"newMapCommittedOnce":true}),
    )?;
    println!(
        "PASS native keyboard layout, painted Settings collision recalculation and held rebind"
    );
    Ok(())
}
mod observation;
use observation::*;
type Identities = BTreeMap<String, Value>;
fn rebind(
    ctx: &mut Context,
    shell: u32,
    identities: &Identities,
    config: &Path,
    action: &Path,
) -> Result<()> {
    super::installed::focus(ctx, shell, "A1")?;
    let (held, commits, offset) = super::installed::held(ctx, shell, false, 1)?;
    let preview = super::installed::preview(ctx, shell, identities, commits, offset)?;
    super::installed::native_selection(&preview, identities, "B")?;
    reload(ctx, &config, &action)?;
    let cancelled = cancel_held(ctx, shell, commits, held)?;
    let final_state = new_binding(ctx, shell, &identities, commits, offset)?;
    save(
        &ctx.opt.output.join("held-layout-rebind.json"),
        &json!({"cancelled":cancelled,"final":final_state}),
    )?;
    ensure(
        !ctx.opt.output.join("unexpected-shortcut-action").exists(),
        "Layout/rebind unexpectedly invoked a configured command",
    )?;
    Ok(())
}
fn reload(ctx: &Context, config: &Path, action: &Path) -> Result<()> {
    let mut text = fs::read_to_string(config)?;
    let old = format!("bindsym Mod4+Tab exec {} app-switcher", action.display());
    ensure(
        text.matches(&old).count() == 1,
        "Authoritative held-rebind seam changed",
    )?;
    text = text.replace(
        &old,
        &format!("bindsym Mod4+F6 exec {} app-switcher", action.display()),
    );
    fs::write(config, text)?;
    registry(ctx, true)?;
    ctx.named("swaymsg", &["reload"])?;
    Ok(())
}
fn cancel_held(
    ctx: &Context,
    shell: u32,
    commits: i64,
    mut held: held_keyboard::Held,
) -> Result<Value> {
    let cancelled = wait("held old generation cancellation", || {
        let s = audit(ctx, shell, "status")?;
        Ok((s["picker"]["visible"] == false
            && s["picker"]["phase"] == "cancelled"
            && s["switchHint"].as_str().is_some_and(|v| v.contains("F6")))
        .then_some(s))
    })?;
    held.assert_held()?;
    ensure(
        cancelled["picker"]["commits"] == commits,
        "Held rebind committed old gesture",
    )?;
    held.release()?;
    ensure(
        audit(ctx, shell, "status")?["picker"]["commits"] == commits,
        "Old modifier release committed after cancellation",
    )?;
    Ok(cancelled)
}
fn new_binding(
    ctx: &Context,
    shell: u32,
    identities: &Identities,
    commits: i64,
    offset: u64,
) -> Result<Value> {
    let mut next = held_keyboard::Held::start(ctx, false, 0)?;
    next.key(64)?; // Linux KEY_F6; the helper adds the protocol's XKB offset.
    let preview = super::installed::preview(ctx, shell, identities, commits, offset)?;
    super::installed::native_selection(&preview, identities, "B")?;
    next.release()?;
    let final_state = wait("new authoritative rebind commits once", || {
        let s = audit(ctx, shell, "status")?;
        Ok((s["picker"]["commits"] == commits + 1 && s["active"] == "B").then_some(s))
    })?;
    Ok(final_state)
}
