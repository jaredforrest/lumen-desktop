use super::*;

pub(super) fn login(
    options: &Options,
    out: &Path,
    assets: &std::path::Path,
    f: &mut Fixture,
    requests: &Arc<Mutex<Vec<Value>>>,
) -> Result<(usize, Vec<&'static str>)> {
    let (greeterfile, greeter) = login::show_greeter(out, assets, f)?;
    let mut checks = login::rejected(f, requests, &greeterfile)?;
    login::accepted(f, requests, greeter, &mut checks)?;
    login::timing(options, out, &mut checks)?;
    Ok((greeter, checks))
}

pub(super) fn previews(
    out: &Path,
    assets: &std::path::Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let (preview, preview_child) = preview::preview(out, assets, f, checks)?;
    preview::states(f, checks, &preview)?;
    preview::resolutions(f, checks, &preview, preview_child)?;
    Ok(())
}

pub(super) fn lock_screen(
    options: &Options,
    out: &Path,
    assets: &std::path::Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let (pamdir, pam, lockfile) = lock::config(out, assets)?;
    let secure = |fixture: &Fixture| {
        fixture
            .ipc(&lockfile, "auth", "secure")
            .map(|v| v == "true")
    };
    let lock = lock::failed_pam(
        out,
        f,
        checks,
        PamFiles {
            pamdir: &pamdir,
            pam: &pam,
            lockfile: &lockfile,
        },
        &secure,
    )?;
    lock::successful_pam(f, checks, &pamdir, &pam, lock)?;
    lock::wrapper(options, out, f, checks, (&lockfile, &secure))?;
    lock::crash(out, f, checks, &lockfile, &secure)?;
    Ok(())
}

pub(super) fn results(
    out: &Path,
    requests: &Arc<Mutex<Vec<Value>>>,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let logs = ["greeter", "preview", "lock", "lock-crash"]
        .iter()
        .map(|name| fs::read_to_string(out.join(format!("{name}.log"))))
        .collect::<std::io::Result<Vec<_>>>()?
        .join("\n");
    require(
        ![
            "Failed to load configuration",
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Cannot assign [undefined]",
        ]
        .iter()
        .any(|needle| logs.contains(needle)),
        "QML errors in auth log",
    )?;
    save(
        &out.join("result.json"),
        &json!({"passed":true,"checks":checks,"requests":*requests.lock().unwrap()}),
    )?;
    println!("{}", out.join("result.json").display());
    Ok(())
}
