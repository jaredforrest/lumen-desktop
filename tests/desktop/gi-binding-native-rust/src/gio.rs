use super::*;

fn session(
    py: Python<'_>,
) -> PyResult<(Bound<'_, PyModule>, Bound<'_, PyModule>, Bound<'_, PyAny>)> {
    let gi = py.import("gi")?;
    gi.call_method1("require_version", ("Gio", "2.0"))?;
    let gio = py.import("gi.repository.Gio")?;
    let glib = py.import("gi.repository.GLib")?;
    let bus_type = gio.getattr("BusType")?.getattr("SESSION")?;
    let connection = gio.call_method1("bus_get_sync", (bus_type, py.None()))?;
    Ok((gio, glib, connection))
}

const CLOSURE_XML: &str = "<node><interface name=\"org.lumen.ReaderTest\"><method name=\"Echo\"><arg type=\"s\" \
    direction=\"in\"/><arg type=\"s\" direction=\"out\"/></method><method name=\"Delayed\"><arg type=\"s\" \
    direction=\"in\"/><arg type=\"s\" direction=\"out\"/></method></interface></node>";
pub(super) fn closure_server(owner_file: &Path) -> Result<()> {
    configure_python(None, &env::vars().collect())?;
    Python::attach(|py| -> PyResult<()> {
        let (gio, glib, connection) = session(py)?;
        let node = gio
            .getattr("DBusNodeInfo")?
            .call_method1("new_for_xml", (CLOSURE_XML,))?;
        let interface = node.getattr("interfaces")?.get_item(0)?;
        let registration = connection.call_method1(
            "register_object_with_closures2",
            (
                "/test",
                interface,
                wrap_pyfunction!(method_callback, py)?,
                py.None(),
                py.None(),
            ),
        )?;
        let owner: String = connection.call_method0("get_unique_name")?.extract()?;
        fs::write(owner_file, owner)
            .map_err(|error| pyo3::exceptions::PyOSError::new_err(error.to_string()))?;
        let loop_ = glib.getattr("MainLoop")?.call0()?;
        loop_.call_method0("run")?;
        drop(registration);
        Ok(())
    })?;
    Ok(())
}
pub(super) fn closure_calls(owner: &str) -> Result<()> {
    configure_python(None, &env::vars().collect())?;
    Python::attach(|py| -> PyResult<()> {
        let (gio, glib, connection) = session(py)?;
        let result_type = glib.getattr("VariantType")?.call_method1("new", ("(s)",))?;
        for index in 0..20 {
            for method in ["Echo", "Delayed"] {
                let value = index.to_string();
                let parameters = glib.getattr("Variant")?.call1(("(s)", (value.as_str(),)))?;
                let result = connection.call_method1(
                    "call_sync",
                    (
                        owner,
                        "/test",
                        "org.lumen.ReaderTest",
                        method,
                        parameters,
                        result_type.clone(),
                        gio.getattr("DBusCallFlags")?.getattr("NONE")?,
                        2000,
                        py.None(),
                    ),
                )?;
                let response: (String,) = result.call_method0("unpack")?.extract()?;
                assert_eq!(response.0, value, "{method} response {index}");
            }
        }
        Ok(())
    })?;
    Ok(())
}
