use super::*;

pub(super) fn views(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    first: &str,
    second: &str,
) -> Result<()> {
    for (mode, number) in [
        ("list", "2"),
        ("grid", "1"),
        ("gallery", "4"),
        ("columns", "3"),
    ] {
        viewport::open(fixture, first, number)?;
        viewport::scroll(fixture, children, pointer)?;
        let before = viewport::capture(fixture, first, mode)?;
        let (preference, preference_time) = viewport::set_preference(fixture, second)?;
        let (initial, after) = viewport::back(fixture, first, mode, &before)?;
        viewport::verify(first, mode, &preference, &preference_time, initial, &after)?;
        refresh::reload(fixture, &before)?;
        refresh::failed_path(fixture, first)?;
        refresh::sort(fixture, checks, mode)?;
        checks.push(
            format!("{mode} selection, view and scrolled viewport survive Back, refresh and failed navigation"));
    }
    Ok(())
}

pub(super) fn navigate(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    first: &str,
    second: &str,
    third: &str,
) -> Result<()> {
    let second_tab = history_tabs::first_tab(fixture, children, pointer)?;
    history_tabs::second_tab(fixture, children, checks, pointer, &second_tab)?;
    history_tabs::branch(fixture, checks, first, second, third)?;
    let filtered = history_tabs::filter(fixture)?;
    history_tabs::restore(fixture, checks, second, &filtered)?;
    Ok(())
}

pub(super) fn recover(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    shell: usize,
    pointer: usize,
    second: &str,
    third: &str,
) -> Result<()> {
    history_backend::race(fixture, children, checks, shell, second, third)?;
    let committed = history_backend::stop(fixture, children, shell)?;
    history_backend::restart(fixture, checks, &committed)?;
    history_backend::no_filter(fixture)?;
    history_backend::select_all(fixture, children, pointer)?;
    history_backend::overflow(fixture, checks, second, &committed)?;
    Ok(())
}

pub(super) fn history_inner(options: &Options) -> Result<()> {
    let mut envs = history_setup::environment(options)?;
    let runtime = PathBuf::from(envs.get("XDG_RUNTIME_DIR").ok_or("Runtime missing")?);
    let folders = history_setup::seed(&envs)?;
    let qml = history_setup::assets(options, &mut envs, &folders)?;
    let mut fixture = Fixture {
        envs,
        qml,
        out: options.output.clone(),
        folders,
    };
    let mut children = Children(Vec::new());
    let mut checks = Vec::new();
    services::jobs(&runtime, &fixture, &mut children)?;
    history_setup::compositor(options, &runtime, &mut fixture, &mut children)?;
    let (shell, pointer) = history_setup::launch(options, &fixture, &mut children)?;
    let first = fixture.folders["First"].clone();
    let second = fixture.folders["Second"].clone();
    let third = fixture.folders["Third"].clone();
    history::views(
        &fixture,
        &mut children,
        &mut checks,
        pointer,
        &first,
        &second,
    )?;
    history::navigate(
        &fixture,
        &mut children,
        &mut checks,
        pointer,
        &first,
        &second,
        &third,
    )?;
    history::recover(
        &fixture,
        &mut children,
        &mut checks,
        shell,
        pointer,
        &second,
        &third,
    )?;
    history_failures::removed_tab(&fixture, &mut children, &mut checks, pointer, &first)?;
    let selected = history_failures::replace(&fixture, &mut children, pointer)?;
    history_failures::refresh(&fixture, &mut checks, &selected)?;
    history_failures::report(&fixture, &mut checks)
}
