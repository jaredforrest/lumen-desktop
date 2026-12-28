use super::*;
pub fn modern_glib_runner_and_explicit_legacy_policy() -> PyResult<()> {
    Python::attach(|py| {
        let warnings = py.import("warnings")?;
        let builtins = py.import("builtins")?;
        let none = py.None();
        let catcher = warnings.call_method0("catch_warnings")?;
        catcher.call_method0("__enter__")?;
        let modern = (|| -> PyResult<_> {
            warnings.call_method1("simplefilter", ("error",))?;
            let asyncio = py.import("asyncio")?;
            let events = py.import("gi.events")?;
            let vars = builtins.call_method1("vars", (&events,))?;
            assert!(!vars.contains("GLibEventLoopPolicy")?);

            run_modern(py, &events, &asyncio)?;
            run_main_loop(py)?;
            assert!(!vars.contains("GLibEventLoopPolicy")?);
            Ok((asyncio, events))
        })();
        catcher.call_method1("__exit__", (&none, &none, &none))?;
        let (asyncio, events) = modern?;

        let names = builtins.call_method1("dir", (&events,))?;
        assert!(names.contains("GLibEventLoopPolicy")?);
        let diagnostics = check_legacy(py, &warnings, &builtins, &events, &asyncio)?;
        verify_policy_warning(&diagnostics, &builtins)
    })
}
fn run_modern<'py>(
    py: Python<'py>,
    events: &Bound<'py, PyAny>,
    asyncio: &Bound<'py, PyAny>,
) -> PyResult<()> {
    let none = py.None();
    let kwargs = PyDict::new(py);
    kwargs.set_item("loop_factory", events.getattr("GLibEventLoop")?)?;
    let runner = asyncio.getattr("Runner")?.call((), Some(&kwargs))?;
    runner.call_method0("__enter__")?;
    let result = (|| -> PyResult<i32> {
        let kwargs = PyDict::new(py);
        kwargs.set_item("result", 23)?;
        let pending = asyncio.call_method("sleep", (0,), Some(&kwargs))?;
        runner.call_method1("run", (pending,))?.extract()
    })();
    runner.call_method1("__exit__", (&none, &none, &none))?;
    assert_eq!(result?, 23);
    Ok(())
}

fn check_legacy<'py>(
    py: Python<'py>,
    warnings: &Bound<'py, PyAny>,
    builtins: &Bound<'py, PyAny>,
    events: &Bound<'py, PyAny>,
    asyncio: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let none = py.None();
    let kwargs = PyDict::new(py);
    kwargs.set_item("record", true)?;
    let catcher = warnings
        .getattr("catch_warnings")?
        .call((), Some(&kwargs))?;
    let diagnostics = catcher.call_method0("__enter__")?;
    let legacy = (|| -> PyResult<()> {
        warnings.call_method1(
            "simplefilter",
            ("always", builtins.getattr("DeprecationWarning")?),
        )?;
        let policy = events.getattr("GLibEventLoopPolicy")?;
        let name: String = policy.getattr("__qualname__")?.extract()?;
        assert_eq!(name, "GLibEventLoopPolicy");
        let policy = policy.call0()?;
        run_legacy(py, &policy, asyncio)
    })();
    catcher.call_method1("__exit__", (&none, &none, &none))?;
    legacy?;
    Ok(diagnostics)
}

fn run_legacy<'py>(
    py: Python<'py>,
    policy: &Bound<'py, PyAny>,
    asyncio: &Bound<'py, PyAny>,
) -> PyResult<()> {
    let none = py.None();
    policy.call_method0("__enter__")?;
    let result = (|| -> PyResult<i32> {
        let kwargs = PyDict::new(py);
        kwargs.set_item("result", 41)?;
        let pending = asyncio.call_method("sleep", (0,), Some(&kwargs))?;
        asyncio
            .call_method0("get_event_loop")?
            .call_method1("run_until_complete", (pending,))?
            .extract()
    })();
    policy.call_method1("__exit__", (&none, &none, &none))?;
    assert_eq!(result?, 41);
    Ok(())
}

fn verify_policy_warning(
    diagnostics: &Bound<'_, PyAny>,
    builtins: &Bound<'_, PyAny>,
) -> PyResult<()> {
    assert!(diagnostics.len()? > 0);
    let mut policy_warning = false;
    for item in diagnostics.try_iter()? {
        let item = item?;
        let category = item.getattr("category")?;
        assert!(
            builtins
                .call_method1(
                    "issubclass",
                    (category, builtins.getattr("DeprecationWarning")?)
                )?
                .extract::<bool>()?
        );
        let message = item.getattr("message")?.str()?.to_string();
        if message.contains("AbstractEventLoopPolicy") {
            policy_warning = true;
        }
    }
    assert!(policy_warning);
    Ok(())
}
fn run_main_loop(py: Python<'_>) -> PyResult<()> {
    let glib = py.import("gi.repository.GLib")?;
    let main = glib.getattr("MainLoop")?.call0()?;
    glib.call_method1("idle_add", (main.getattr("quit")?,))?;
    main.call_method0("run")?;
    Ok(())
}
