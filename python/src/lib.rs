use std::fs;
use std::path::PathBuf;

use isrepo_core::{default_home, export, parse, Error, ExportOptions, Filter, Format, Library};
use pyo3::exceptions::{PyConnectionError, PyLookupError, PyOSError, PyValueError};
use pyo3::prelude::*;

fn to_py(e: Error) -> PyErr {
    let message = e.to_string();
    match e {
        Error::NotFound(_) => PyLookupError::new_err(message),
        Error::Network(_) | Error::Checksum(_) => PyConnectionError::new_err(message),
        Error::Io(_) => PyOSError::new_err(message),
        _ => PyValueError::new_err(message),
    }
}

fn library() -> PyResult<Library> {
    Library::open(default_home()).map_err(to_py)
}

fn json(value: &impl serde::Serialize) -> PyResult<String> {
    serde_json::to_string(value).map_err(|e| to_py(e.into()))
}

#[pyfunction]
fn main(py: Python<'_>, args: Vec<String>) -> u8 {
    py.detach(|| isrepo::run(args))
}

#[pyfunction]
fn search(
    query: &str,
    category: Option<String>,
    language: Option<String>,
    author: Option<String>,
) -> PyResult<String> {
    json(&library()?.search(query, &Filter { category, language, author }))
}

#[pyfunction]
fn work(key: &str) -> PyResult<String> {
    json(library()?.work(key).map_err(to_py)?)
}

#[pyfunction]
fn sources() -> PyResult<String> {
    json(&library()?.sources())
}

#[pyfunction]
fn fetch(py: Python<'_>, key: &str, edition: Option<usize>) -> PyResult<PathBuf> {
    let library = library()?;
    let work = library.work(key).map_err(to_py)?;
    let edition = library.edition(work, edition).map_err(to_py)?;
    py.detach(|| library.fetch(edition)).map_err(to_py)
}

#[pyfunction]
fn convert(
    py: Python<'_>,
    key: &str,
    format: &str,
    edition: Option<usize>,
    links: bool,
    ids: bool,
    pages: bool,
) -> PyResult<String> {
    let format: Format = format.parse().map_err(to_py)?;
    let library = library()?;
    let work = library.work(key).map_err(to_py)?;
    let edition = library.edition(work, edition).map_err(to_py)?;
    py.detach(|| {
        if edition.format != "mARkdown" {
            return Err(Error::Invalid(format!("{} files cannot be converted yet", edition.format)));
        }
        let text = fs::read_to_string(library.fetch(edition)?)?;
        let mut out = Vec::new();
        let options = ExportOptions { links, ids, pages };
        export(&mut out, format, work, edition, library.source(&edition.source_id), &parse(&text), options)?;
        String::from_utf8(out).map_err(|e| Error::Invalid(e.to_string()))
    })
    .map_err(to_py)
}

#[pyfunction]
fn update(py: Python<'_>) -> PyResult<(bool, String)> {
    let mut library = library()?;
    let changed = py.detach(|| library.update()).map_err(to_py)?;
    Ok((changed, library.version().to_owned()))
}

#[pymodule]
fn _isrepo(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(main, m)?)?;
    m.add_function(wrap_pyfunction!(search, m)?)?;
    m.add_function(wrap_pyfunction!(work, m)?)?;
    m.add_function(wrap_pyfunction!(sources, m)?)?;
    m.add_function(wrap_pyfunction!(fetch, m)?)?;
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    m.add_function(wrap_pyfunction!(update, m)?)
}
