use super::*;

pub(super) fn configure_python(
    atspi: Option<&Path>,
    values: &BTreeMap<String, String>,
) -> Result<()> {
    // SAFETY: These variables are set before the embedded interpreter starts. No worker threads
    // are active in this fixture when Python is initialized.
    unsafe {
        env::set_var("PYTHONPATH", env!("LUMEN_GI_PYTHONPATH"));
        let mut typelibs = env!("LUMEN_GI_TYPELIB_PATH").to_owned();
        if let Some(atspi) = atspi {
            typelibs = format!(
                "{}:{typelibs}",
                atspi.join("lib/girepository-1.0").display()
            );
        }
        env::set_var("GI_TYPELIB_PATH", typelibs);
        for key in [
            "DBUS_SESSION_BUS_ADDRESS",
            "DBUS_SYSTEM_BUS_ADDRESS",
            "AT_SPI_BUS_ADDRESS",
        ] {
            if let Some(value) = values.get(key) {
                env::set_var(key, value);
            }
        }
    }
    Ok(())
}
pub(super) fn find_action<'py>(
    atspi: &Bound<'py, PyModule>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let accessible = atspi.getattr("Accessible")?;
    let mut pending = std::collections::VecDeque::from([atspi.call_method1("get_desktop", (0,))?]);
    let mut visited = 0;
    while let Some(item) = pending.pop_front() {
        visited += 1;
        if visited > 1000 {
            return Err(pyo3::exceptions::PyRuntimeError::new_err(
                "AT-SPI tree bound",
            ));
        }
        let name = accessible
            .call_method1("get_name", (&item,))?
            .extract::<String>()?;
        if name == "Action sentinel" {
            return Ok(Some(item));
        }
        let count = accessible
            .call_method1("get_child_count", (&item,))?
            .extract::<usize>()?;
        for index in 0..count {
            pending.push_back(accessible.call_method1("get_child_at_index", (&item, index))?);
        }
    }
    Ok(None)
}
pub(super) fn assert_deprecated_alias(
    py: Python<'_>,
    action: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
    alias: &str,
) -> PyResult<()> {
    let method = action.getattr(alias)?;
    let warnings = py.import("warnings")?;
    let catcher = warnings.call_method0("catch_warnings")?;
    catcher.call_method0("__enter__")?;
    let result = (|| -> PyResult<_> {
        warnings.call_method1("simplefilter", ("error",))?;
        method.call1((target, 0))
    })();
    let none = py.None();
    catcher.call_method1("__exit__", (&none, &none, &none))?;
    let error = result.err().ok_or_else(|| {
        pyo3::exceptions::PyAssertionError::new_err(format!("{alias} lost its deprecation"))
    })?;
    let deprecated = error.is_instance_of::<PyDeprecationWarning>(py)
        || error
            .value(py)
            .getattr("__cause__")?
            .is_instance_of::<PyDeprecationWarning>();
    if !deprecated {
        return Err(pyo3::exceptions::PyAssertionError::new_err(format!(
            "{alias} raised {error}, not DeprecationWarning"
        )));
    }
    Ok(())
}
