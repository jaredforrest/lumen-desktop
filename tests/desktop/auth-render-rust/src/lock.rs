use super::*;

pub(super) fn config(out: &Path, assets: &std::path::Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let pamdir = out.join("pam");
    fs::create_dir(&pamdir)?;
    let pam = pam_lib()?;
    let lockfile = assets.join("auth/lock.qml");
    let lock_source = fs::read_to_string(&lockfile)?
        .replace(
            "config: \"swaylock\"",
            &format!(
                "config: \"fixture\"\n        configDirectory: \"{}\"",
                pamdir.display()
            ),
        )
        .replace(
            "onCompleted: result => {",
            "onCompleted: result => {\n            console.log(\"fixture-auth-result\", result);",
        );
    fs::write(&lockfile, lock_source)?;
    Ok((pamdir, pam, lockfile))
}

pub(super) fn failed_pam(
    out: &Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    pamdir: &std::path::Path,
    pam: &std::path::Path,
    lockfile: &std::path::Path,
    secure: &dyn Fn(&Fixture) -> Result<bool>,
) -> Result<usize> {
    fs::write(
        pamdir.join("fixture"),
        format!(
            "auth required {}\naccount required {}\n",
            pam.join("pam_deny.so").display(),
            pam.join("pam_permit.so").display()
        ),
    )?;
    let lock = f.launch(&["quickshell", "-p", &path(lockfile)], "lock")?;
    wait("secure lock", || Ok(secure(f).ok().filter(|v| *v)))?;
    f.call(&[
        "wtype",
        "-s",
        "300",
        "fixture-password",
        "-k",
        "Return",
        "-s",
        "100",
    ])?;
    wait("failed PAM response", || {
        Ok(fs::read_to_string(out.join("lock.log"))?
            .contains("fixture-auth-result")
            .then_some(()))
    })?;
    require(secure(f)?, "PAM denial released lock")?;
    checks.push("failed PAM authentication keeps compositor locked");
    Ok(lock)
}

pub(super) fn successful_pam(
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    pamdir: &std::path::Path,
    pam: &std::path::Path,
    lock: usize,
) -> Result<()> {
    fs::write(
        pamdir.join("fixture"),
        format!(
            "auth required {}\naccount required {}\n",
            pam.join("pam_permit.so").display(),
            pam.join("pam_permit.so").display()
        ),
    )?;
    f.call(&[
        "wtype",
        "-s",
        "300",
        "fixture-password",
        "-k",
        "Return",
        "-s",
        "100",
    ])?;
    wait("successful PAM release", || {
        Ok(f.children[lock].try_wait()?.map(|_| ()))
    })?;
    checks.push("successful PAM authentication releases lock");
    Ok(())
}

pub(super) fn wrapper(
    options: &Options,
    out: &Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    lockfile: &std::path::Path,
    secure: &dyn Fn(&Fixture) -> Result<bool>,
) -> Result<()> {
    if let Some(wrapper) = &options.lock_wrapper {
        let source = fs::read_to_string(wrapper)?;
        let pattern = regex::Regex::new(r"/nix/store/[a-z0-9]+-lumen-auth-assets/lock\.qml")?;
        let edited = pattern.replace_all(&source, path(lockfile)).into_owned();
        require(edited != source, "Packaged lock wrapper has no asset path")?;
        let target = out.join("lock-wrapper");
        fs::write(&target, edited)?;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o700))?;
        f.call(&[&path(&target)])?;
        require(secure(f)?, "Wrapper did not lock")?;
        let start = Instant::now();
        f.call(&[&path(&target)])?;
        require(
            secure(f)? && start.elapsed() < Duration::from_secs(3),
            "Duplicate wrapper changed coverage",
        )?;
        checks.push("packaged wrapper waits for coverage and handles duplicate locking");
        f.call(&[
            "wtype",
            "-s",
            "300",
            "fixture-password",
            "-k",
            "Return",
            "-s",
            "100",
        ])?;
        wait("wrapper release", || {
            Ok((!secure(f).unwrap_or(false)).then_some(()))
        })?;
    }
    Ok(())
}

pub(super) fn crash(
    out: &Path,
    f: &mut Fixture,
    checks: &mut Vec<&'static str>,
    lockfile: &std::path::Path,
    secure: &dyn Fn(&Fixture) -> Result<bool>,
) -> Result<()> {
    let crash = f.launch(&["quickshell", "-p", &path(lockfile)], "lock-crash")?;
    wait("crash lock", || Ok(secure(f).ok().filter(|v| *v)))?;
    f.stop(crash)?;
    f.call(&[
        "grim",
        "-o",
        "HEADLESS-1",
        &path(&out.join("crash-closed.png")),
    ])?;
    f.call(&[
        "grim",
        "-o",
        "HEADLESS-2",
        &path(&out.join("crash-closed-secondary.png")),
    ])?;
    require(
        unique_pixels(&out.join("crash-closed.png"))? == 1
            && unique_pixels(&out.join("crash-closed-secondary.png"))? == 1,
        "Locker death exposed a desktop",
    )?;
    checks.push("locker process death leaves compositor covered");
    Ok(())
}

fn pam_lib() -> Result<PathBuf> {
    for entry in fs::read_dir("/nix/store")? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().contains("-linux-pam-") {
            let path = entry.path().join("lib/security/pam_deny.so");
            if path.is_file() {
                return Ok(path.parent().unwrap().to_owned());
            }
        }
    }
    Err(fail("Pinned Linux PAM library unavailable"))
}
