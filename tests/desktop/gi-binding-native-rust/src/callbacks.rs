use super::*;

#[pyfunction]
fn reply(py: Python<'_>, invocation: Py<PyAny>, parameters: Py<PyAny>) -> PyResult<bool> {
    invocation
        .bind(py)
        .call_method1("return_value", (parameters,))?;
    Ok(false)
}
#[pyfunction]
pub(super) fn method_callback(
    py: Python<'_>,
    _connection: Py<PyAny>,
    _sender: Py<PyAny>,
    _path: Py<PyAny>,
    _interface: Py<PyAny>,
    method: String,
    parameters: Py<PyAny>,
    invocation: Py<PyAny>,
) -> PyResult<()> {
    if method == "Delayed" {
        let glib = py.import("gi.repository.GLib")?;
        glib.call_method1(
            "idle_add",
            (wrap_pyfunction!(reply, py)?, invocation, parameters),
        )?;
    } else {
        invocation
            .bind(py)
            .call_method1("return_value", (parameters,))?;
    }
    Ok(())
}
