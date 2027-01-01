use super::*;

#[pyfunction]
fn reply(py: Python<'_>, invocation: Py<PyAny>, parameters: Py<PyAny>) -> PyResult<bool> {
    invocation
        .bind(py)
        .call_method1("return_value", (parameters,))?;
    Ok(false)
}
// Gio supplies four routing fields followed by the method, parameters and invocation.
// Extract the entire positional tuple so a binding change cannot silently drop arguments.
type MethodCall = (Py<PyAny>, Py<PyAny>, Py<PyAny>, Py<PyAny>, String, Py<PyAny>, Py<PyAny>);

#[pyfunction(signature = (*args))]
pub(super) fn method_callback(args: &Bound<'_, pyo3::types::PyTuple>) -> PyResult<()> {
    let py = args.py();
    let (_, _, _, _, method, parameters, invocation): MethodCall = args.extract()?;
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
