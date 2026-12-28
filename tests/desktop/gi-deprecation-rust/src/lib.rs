use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::collections::BTreeMap;

mod policy;
pub use policy::modern_glib_runner_and_explicit_legacy_policy;
pub fn modern_imports_are_quiet_and_legacy_use_reports_once() -> PyResult<()> {
    Python::attach(|py| {
        let gi = py.import("gi")?;
        let warnings = py.import("warnings")?;
        let builtins = py.import("builtins")?;
        gi.call_method1("require_version", ("GLib", "2.0"))?;
        gi.call_method1("require_version", ("GioUnix", "2.0"))?;
        let glib = quiet_import(py, &warnings, &builtins)?;
        verify_registry(py)?;
        check_alias(py, &warnings, &glib, &builtins, &gi)
    })
}
fn quiet_import<'py>(
    py: Python<'py>,
    warnings: &Bound<'py, PyAny>,
    builtins: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let none = py.None();
    let catcher = warnings.call_method0("catch_warnings")?;
    catcher.call_method0("__enter__")?;
    let imported = (|| -> PyResult<_> {
        warnings.call_method1("simplefilter", ("error",))?;
        let repository = builtins.call_method1(
            "__import__",
            ("gi.repository", &none, &none, vec!["GLib", "GioUnix"]),
        )?;
        let glib = repository.getattr("GLib")?;
        let gio_unix = repository.getattr("GioUnix")?;
        assert!(
            builtins
                .call_method1("callable", (glib.getattr("MainLoop")?,))?
                .extract::<bool>()?
        );
        assert!(
            builtins
                .call_method1("callable", (gio_unix.getattr("DesktopAppInfo")?,))?
                .extract::<bool>()?
        );
        Ok(glib)
    })();
    catcher.call_method1("__exit__", (&none, &none, &none))?;
    imported
}

fn verify_registry<'py>(py: Python<'py>) -> PyResult<()> {
    let none = py.None();
    let overrides = py.import("gi.overrides")?;
    let deprecated = overrides.getattr("deprecated_attr")?;
    let registered = overrides.getattr("_deprecated_attrs")?;
    let checked = (|| -> PyResult<()> {
        deprecated.call1(("LumenFixture", "alias", "OldTarget"))?;
        deprecated.call1(("LumenFixture", "other", "OtherTarget"))?;
        deprecated.call1(("LumenFixture", "alias", "LatestTarget"))?;
        let entries: BTreeMap<String, String> = registered.get_item("LumenFixture")?.extract()?;
        assert_eq!(
            entries,
            BTreeMap::from([
                ("alias".into(), "LatestTarget".into()),
                ("other".into(), "OtherTarget".into())
            ])
        );
        Ok(())
    })();
    registered.call_method1("pop", ("LumenFixture", &none))?;
    checked
}

fn check_alias<'py>(
    py: Python<'py>,
    warnings: &Bound<'py, PyAny>,
    glib: &Bound<'py, PyAny>,
    builtins: &Bound<'py, PyAny>,
    gi: &Bound<'py, PyAny>,
) -> PyResult<()> {
    let none = py.None();
    let kwargs = PyDict::new(py);
    kwargs.set_item("record", true)?;
    let catcher = warnings
        .getattr("catch_warnings")?
        .call((), Some(&kwargs))?;
    let diagnostics = catcher.call_method0("__enter__")?;
    let legacy = (|| -> PyResult<_> {
        warnings.call_method1("simplefilter", ("always",))?;
        glib.getattr("unix_signal_add_full")
    })();
    catcher.call_method1("__exit__", (&none, &none, &none))?;
    let legacy = legacy?;
    assert_eq!(diagnostics.len()?, 1);
    let item = diagnostics.get_item(0)?;
    verify_warning(builtins, gi, &item)?;
    assert!(
        builtins
            .call_method1("callable", (legacy,))?
            .extract::<bool>()?
    );
    Ok(())
}

fn verify_warning(
    builtins: &Bound<'_, PyAny>,
    gi: &Bound<'_, PyAny>,
    item: &Bound<'_, PyAny>,
) -> PyResult<()> {
    assert!(
        builtins
            .call_method1(
                "issubclass",
                (
                    item.getattr("category")?,
                    gi.getattr("PyGIDeprecationWarning")?
                )
            )?
            .extract::<bool>()?
    );
    assert!(
        item.getattr("message")?
            .str()?
            .to_string()
            .contains("GLibUnix.signal_add")
    );
    Ok(())
}
