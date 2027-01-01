//! Actual broker, native client identity, and production confirmation lifecycle.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::ops::{Deref, DerefMut};
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;

mod replacement;
use replacement::*;
mod clients;
use clients::*;
mod scenarios;
use scenarios::*;
mod dialog;
use self::dialog::*;
#[derive(Clone, Copy)]
struct Session<'a> {
    root: &'a Path,
    options: &'a Options,
    envs: &'a Environment,
    qml: &'a Path,
}
struct Bystander<'a> {
    bystander_state: &'a Path,
    bystander: &'a mut Managed,
    bystander_node: &'a Value,
}
struct StatePaths<'a> {
    target_state: &'a Path,
    retired_state: &'a Path,
    bystander_state: &'a Path,
}
pub(super) fn run(options: Options) -> Result<()> {
    let broker = fs::canonicalize(options.broker.as_ref().ok_or("--broker required")?)?;
    let source = fs::canonicalize(&options.source)?;
    let root = options.output.clone();
    fs::create_dir(&root)?;
    let runtime = tempfile::tempdir()?;
    let mut envs = environment(&root, &runtime, &options, &broker)?;
    let (qml, config) = prepare(&root, &source)?;
    let mut children = Vec::<Child>::new();
    let result = (|| -> Result<()> {
        let keyboard = start(
            (&root, &runtime),
            &options,
            (&config, &qml),
            &mut envs,
            &mut children,
        )?;
        exercise(
            Session {
                root: &root,
                options: &options,
                envs: &envs,
                qml: &qml,
            },
            &broker,
            keyboard,
        )?;
        Ok(())
    })();
    stop(&mut children);
    result
}
fn check_target(
    session: Session<'_>,
    mut keyboard: &mut Keyboard,
    check_bystander: &mut impl FnMut(&mut Keyboard) -> Result<()>,
) -> Result<(Managed, PathBuf)> {
    let Session {
        root,
        options,
        envs,
        qml,
    } = session;
    let (mut target, target_state, target_node) = target(&root, &envs, &options)?;
    cancel(session, &target_node, &mut target, &mut keyboard)?;
    check_bystander(&mut keyboard)?;
    terminate(
        &envs,
        &options,
        &qml,
        (&target_node, &mut target),
        &mut keyboard,
    )?;
    check_bystander(&mut keyboard)?;
    Ok((target, target_state))
}
fn dismiss(
    (replacement_state, replacement): (&Path, &mut Managed),
    (bystander_state, bystander): (&Path, &mut Managed),
    keyboard: &mut Keyboard,
    qml: &Path,
    envs: &Environment,
) -> Result<()> {
    live(&replacement_state, replacement)?;
    live(&bystander_state, bystander)?;
    keyboard.special("Return")?;
    wait("stale error dismissed by focused Close", || {
        Ok((state(&qml, &envs)?["visible"] == false).then_some(()))
    })?;
    Ok(())
}
mod setup;
use setup::{environment, start};
fn prepare(root: &Path, source: &Path) -> Result<(PathBuf, PathBuf)> {
    let qml = root.join("confirmation.qml");
    fs::write(
        &qml,
        include_str!("../acceptance.qml")
            .replace("@SHELL_URI@", &format!("file://{}", source.display())),
    )?;
    let config = root.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1100x800\nxwayland disable\nseat seat0 fallback true\nfocus_follows_mouse \
            no\nfor_window [all] floating enable\n",
    )?;
    Ok((qml, config))
}
fn exercise(session: Session<'_>, broker: &Path, mut keyboard: Keyboard) -> Result<()> {
    let Session {
        root,
        options,
        envs,
        ..
    } = session;
    let (mut bystander, bystander_state, bystander_node) = bystander(&root, &envs, &options)?;
    let mut check_bystander = |keyboard: &mut Keyboard| {
        bystander_live(
            (&bystander_state, &mut bystander),
            &bystander_node,
            &envs,
            &options.sway,
            keyboard,
        )
    };
    let (_target, target_state) = check_target(session, &mut keyboard, &mut check_bystander)?;
    let (_retired, retired_state, mut replacement) = check_replacement(
        session,
        &mut keyboard,
        Bystander {
            bystander_state: &bystander_state,
            bystander: &mut bystander,
            bystander_node: &bystander_node,
        },
        &broker,
    )?;
    finish(
        &root,
        StatePaths {
            target_state: &target_state,
            retired_state: &retired_state,
            bystander_state: &bystander_state,
        },
        &mut replacement,
        &mut bystander,
    )?;
    Ok(())
}
