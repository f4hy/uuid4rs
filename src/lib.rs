//! Drop-in `uuid.uuid4()` that returns genuine stdlib `uuid.UUID` objects.
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use pyo3::exceptions::PyOSError;
use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyType};

const BUF_LEN: usize = 4096;

/// Bumped in forked children so random bytes inherited from the parent are never reused.
static FORK_GEN: AtomicU64 = AtomicU64::new(0);

struct Pool {
    gen: u64,
    pos: usize,
    buf: [u8; BUF_LEN],
}

thread_local! {
    static POOL: RefCell<Pool> =
        const { RefCell::new(Pool { gen: u64::MAX, pos: BUF_LEN, buf: [0; BUF_LEN] }) };
}

/// 16 bytes from the OS CSPRNG, fetched in batches to avoid a syscall per UUID.
fn random_u128() -> Result<u128, getrandom::Error> {
    POOL.with_borrow_mut(|p| {
        let gen = FORK_GEN.load(Ordering::Relaxed);
        if p.pos == BUF_LEN || p.gen != gen {
            getrandom::fill(&mut p.buf)?;
            p.pos = 0;
            p.gen = gen;
        }
        let chunk = &mut p.buf[p.pos..p.pos + 16];
        let v = u128::from_be_bytes(chunk.try_into().unwrap());
        chunk.fill(0);
        p.pos += 16;
        Ok(v)
    })
}

struct Cached {
    uuid_cls: Py<PyType>,
    unknown: Py<PyAny>,
    int_name: Py<PyString>,
    safe_name: Py<PyString>,
}

static CACHED: PyOnceLock<Cached> = PyOnceLock::new();

fn cached(py: Python<'_>) -> PyResult<&Cached> {
    CACHED.get_or_try_init(py, || {
        let uuid = py.import("uuid")?;
        Ok(Cached {
            uuid_cls: uuid.getattr("UUID")?.cast_into::<PyType>()?.unbind(),
            unknown: uuid.getattr("SafeUUID")?.getattr("unknown")?.unbind(),
            int_name: PyString::intern(py, "int").unbind(),
            safe_name: PyString::intern(py, "is_safe").unbind(),
        })
    })
}

#[pyfunction]
fn _after_fork() {
    FORK_GEN.fetch_add(1, Ordering::Relaxed);
}

/// Random 128-bit value with the version 4 and RFC 4122 variant bits set.
fn random_v4() -> PyResult<u128> {
    let r = random_u128().map_err(|e| PyOSError::new_err(e.to_string()))?;
    // Set version 4 (bits 76-79) and the RFC 4122 variant (bits 62-63).
    Ok((r & !((0xf_u128 << 76) | (0b11_u128 << 62))) | (4_u128 << 76) | (0b10_u128 << 62))
}

/// Generate a random UUID (version 4) as a stdlib `uuid.UUID`.
#[pyfunction]
fn uuid4(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let c = cached(py)?;
    let v = random_v4()?;
    let int = v.into_pyobject(py)?;
    // Equivalent to object.__new__(UUID) + object.__setattr__ for both slots,
    // skipping UUID.__init__'s argument parsing and validation.
    unsafe {
        let obj = ffi::PyType_GenericAlloc(c.uuid_cls.as_ptr().cast(), 0);
        let obj = Bound::from_owned_ptr_or_err(py, obj)?;
        if ffi::PyObject_GenericSetAttr(obj.as_ptr(), c.int_name.as_ptr(), int.as_ptr()) < 0
            || ffi::PyObject_GenericSetAttr(obj.as_ptr(), c.safe_name.as_ptr(), c.unknown.as_ptr()) < 0
        {
            return Err(PyErr::fetch(py));
        }
        Ok(obj.unbind())
    }
}

/// Generate a random UUID (version 4) as a string, identical in format to `str(uuid.uuid4())`.
#[pyfunction]
fn uuid4_str(py: Python<'_>) -> PyResult<Bound<'_, PyString>> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = random_v4()?.to_be_bytes();
    let mut out = [0u8; 36];
    let mut i = 0;
    for (n, b) in bytes.iter().enumerate() {
        if matches!(n, 4 | 6 | 8 | 10) {
            out[i] = b'-';
            i += 1;
        }
        out[i] = HEX[(b >> 4) as usize];
        out[i + 1] = HEX[(b & 0xf) as usize];
        i += 2;
    }
    // SAFETY: `out` holds only ASCII hex digits and hyphens.
    Ok(PyString::new(py, unsafe { std::str::from_utf8_unchecked(&out) }))
}

#[pymodule]
fn uuid4rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_function(wrap_pyfunction!(uuid4, m)?)?;
    m.add_function(wrap_pyfunction!(uuid4_str, m)?)?;
    m.add_function(wrap_pyfunction!(_after_fork, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    cached(py)?;
    // os.register_at_fork doesn't exist on Windows, which has no fork() to guard against.
    let os = py.import("os")?;
    if os.hasattr("register_at_fork")? {
        let kwargs = PyDict::new(py);
        kwargs.set_item("after_in_child", m.getattr("_after_fork")?)?;
        os.call_method("register_at_fork", (), Some(&kwargs))?;
    }
    Ok(())
}
