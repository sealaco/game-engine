//! The Python module (`import game_engine`): `call(request: str) -> str`, the same JSON call as
//! the apps'. The GIL is released while the games run; a panic comes back as an `{"error": …}`.

use pyo3::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// One call: a JSON request in, a JSON answer out.
#[pyfunction]
fn call(py: Python<'_>, request: &str) -> String {
    py.detach(|| {
        catch_unwind(AssertUnwindSafe(|| crate::call(request)))
            .unwrap_or_else(|_| r#"{"error":"the engine failed on this request"}"#.to_string())
    })
}

#[pymodule]
fn game_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(call, m)?)
}
