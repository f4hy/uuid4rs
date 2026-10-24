# uuid4rs

A fast, drop-in replacement for `uuid.uuid4()`, written in Rust, that returns **real stdlib
`uuid.UUID` objects**. Pydantic, SQLAlchemy, FastAPI, `isinstance` checks, pickling and anything else
that expects a `uuid.UUID` keep working unchanged.

```python
from uuid4rs import uuid4

u = uuid4()
type(u)   # <class 'uuid.UUID'>, the stdlib class itself, not a look-alike
```

When you only need the string, `uuid4_str()` skips the object entirely:

```python
from uuid4rs import uuid4_str

uuid4_str()   # '3b0f6c1e-8a52-4d4e-9f3a-2c7b9e1d0a46', same format as str(uuid.uuid4())
```

## Benchmarks

Time per call; lower is better. Measured on an Intel Xeon W-2123 (Linux, uv-managed CPython builds).
Run `bench.py` to measure on your own machine; absolute numbers vary between machines.

**Returning a `uuid.UUID`**

| | Python 3.13 | Python 3.14 |
|---|---:|---:|
| `uuid.uuid4()` (stdlib) | 3.1 µs | 1.6 µs |
| `uuid_utils.compat.uuid4()` | 0.51 µs | 0.41 µs |
| **`uuid4rs.uuid4()`** | **0.15 µs** (~20×) | **0.15 µs** (~11×) |

**Returning a `str`**

| | Python 3.13 | Python 3.14 |
|---|---:|---:|
| `str(uuid.uuid4())` (stdlib) | 4.0 µs | 2.3 µs |
| `ruuid.uuid4()` | 1.06 µs | 1.02 µs |
| `str(uuid_utils.uuid4())` | 0.20 µs | 0.20 µs |
| **`uuid4rs.uuid4_str()`** | **0.11 µs** (~35×) | **0.11 µs** (~20×) |

Python 3.14 made the stdlib `uuid4()` much faster, so the gap is smaller there, but it's still an order of
magnitude.

**Will this speed up my app?** Probably not much, unless you create UUIDs in bulk. Saving ~1.5–3 µs per
UUID is invisible next to a typical web request. It matters when you generate many UUIDs at once, for
example bulk-inserting rows, tagging events in a pipeline, or tight loops.

## Why the stdlib is slow

`uuid.uuid4()` is essentially `UUID(bytes=os.urandom(16), version=4)`, and both halves are expensive:

1. **A system call per UUID.** `os.urandom(16)` asks the kernel for 16 bytes every single time
   (~1.5 µs here).
2. **Pure-Python construction.** `UUID.__init__` parses and validates its arguments, converts bytes to an
   int, and sets the version bits in Python (~0.6 µs). Python 3.14 shortcuts this part, which is most of
   its speedup.

## How uuid4rs is faster

1. **Batched OS randomness.** Each thread reads 4 KiB from the OS random source (the same source as
   `os.urandom`, via the [`getrandom`](https://crates.io/crates/getrandom) crate) and hands out 16 bytes
   per UUID, so there's one system call per 256 UUIDs instead of one per UUID. Used bytes are zeroed
   immediately.
2. **Direct object construction.** The version and variant bits are set in Rust. The `UUID` instance is
   then allocated and its two slots (`int` and `is_safe`) filled through the C API: the same thing
   `object.__new__(UUID)` followed by `object.__setattr__` does, without running `UUID.__init__`.
3. **Direct string formatting.** `uuid4_str()` writes the 36 hex-and-hyphen characters straight into a
   buffer and builds the `str` from that, never creating a `UUID` or Python int.

## Compared with other libraries

**[uuid-utils](https://github.com/aminalaee/uuid-utils)** is an excellent, much broader library
(UUID versions 1 and 3–8, parsing and more), and its native `uuid_utils.uuid4()` is faster than `uuid4rs.uuid4()`.
But its native functions return its **own** `UUID` type, not `uuid.UUID`, so they can't be passed where a
stdlib UUID is expected. Its `uuid_utils.compat` module does return stdlib objects using the same
`object.__new__` trick, but runs that trick as three Python-level calls. uuid4rs does the equivalent in
Rust, which is about 3× faster on 3.13. If you need more than v4, use uuid-utils.

**[ruuid](https://pypi.org/project/ruuid/)** has a similar goal but returns only strings, is ~9×
slower than `uuid4rs.uuid4_str()`, and was last released in February 2021 with Linux x86-64 wheels only.

## Correctness and safety

- **Randomness:** bytes come from the operating system's cryptographically secure generator, exactly as
  with `os.urandom`. There's no user-space PRNG.
- **Fork safety:** after `os.fork()` (as used by gunicorn, uvicorn workers and multiprocessing) the child
  discards any random bytes inherited from the parent, via `os.register_at_fork`, so parent and children
  never produce the same UUIDs. This is tested.
- **Threads:** each thread has its own buffer, so there's no locking and no sharing.
- **Tests** cover the `uuid.UUID` type, the version and variant bits, the distribution of every random
  bit, equality and hash against UUIDs constructed by the stdlib, pickle and copy, immutability,
  uniqueness across threads, fork behaviour, and pydantic round-trips.

## Caveats

- `uuid4()` relies on stdlib `uuid.UUID` storing its state in the `int` and `is_safe` slots. That's
  been true for every supported CPython version (3.9–3.14) and is checked by the test suite, but it
  is an implementation detail.
- Only version 4 is provided.
- CPython only. Not yet tested on free-threaded (no-GIL) builds.

## Installation

Not yet published to PyPI. Install from GitHub (this needs a Rust toolchain):

```sh
pip install git+https://github.com/f4hy/uuid4rs
```

## Using with FastAPI / pydantic

```python
import uuid

from pydantic import BaseModel, Field
from uuid4rs import uuid4

class Item(BaseModel):
    id: uuid.UUID = Field(default_factory=uuid4)
```

With SQLAlchemy: `mapped_column(Uuid, primary_key=True, default=uuid4)`.

## Development

```sh
uv sync --group dev   # builds the extension in release mode
uv run pytest
uv run python bench.py
```

After editing Rust code, rebuild with `uv sync --group dev --reinstall-package uuid4rs`.

## License

MIT
