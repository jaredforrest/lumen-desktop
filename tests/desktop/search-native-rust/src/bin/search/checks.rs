use super::*;
pub(super) fn run_checks(t: &mut Test) -> Result<()> {
    query_cases(t)?;
    provider_cases(t)?;
    image_cases(t)?;
    quota::start(t)?;
    quota::working_set(t)?;
    quota::dismiss(t)?;
    quota::reopen(t)?;
    ensure(t.checks.len() == 19, "Search check count changed")?;
    let result = json!({"passed":true,"checks":t.checks,"launcher":s(&t.o.launcher),"sway":s(&t.o.sway),
            "effects":t.o.effects,"hostClipboardUntouched":true,
            "externalOpenBoundary":
                "Validated selected identity at dispatch; external handler may reopen the path later."});
    fs::write(
        t.f.out.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("{result}");
    Ok(())
}

fn query_cases(t: &mut Test) -> Result<()> {
    queries::initial(t)?;
    queries::late(t)?;
    queries::preview(t)?;
    queries::slow(t)?;
    queries::replace(t)?;
    queries::open(t)?;
    queries::quoted(t)?;
    queries::retired(t)?;
    Ok(())
}
fn provider_cases(t: &mut Test) -> Result<()> {
    let token = provider::loss(t)?;
    provider::restart(t, token)?;
    provider::removed(t)?;
    provider::stale(t)?;
    provider::categories(t)?;
    let pid = deadlines::hang(t)?;
    deadlines::timeout(t, pid)?;
    deadlines::pending(t)?;
    deadlines::reply(t)?;
    deadlines::observer(t)
}
fn image_cases(t: &mut Test) -> Result<()> {
    let held = preview::hold(t)?;
    let before = preview::refresh(t)?;
    preview::verify(t, held, before)?;
    let (image, snapshot) = preview::replace(t)?;
    preview::bytes(t, &snapshot)?;
    preview::pixels(t, &image, &snapshot)?;
    let (captured, pressed) = capture::press(t)?;
    let removed = capture::remove(t, &captured)?;
    let fresh = capture::reopen(t, captured, pressed, removed)?;
    capture::open(t, fresh)
}
