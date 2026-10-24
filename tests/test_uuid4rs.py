import copy
import os
import pickle
import sys
import threading
import uuid

import pytest

import uuid4rs
from uuid4rs import uuid4


def test_returns_stdlib_uuid():
    u = uuid4()
    assert type(u) is uuid.UUID
    assert u.version == 4
    assert u.variant == uuid.RFC_4122
    assert u.is_safe is uuid.SafeUUID.unknown


def test_matches_stdlib_constructed_equivalent():
    u = uuid4()
    same = uuid.UUID(str(u))
    assert same == u
    assert hash(same) == hash(u)
    assert uuid.UUID(bytes=u.bytes) == u
    assert uuid.UUID(int=u.int) == u


def test_pickle_and_copy():
    u = uuid4()
    assert pickle.loads(pickle.dumps(u)) == u
    assert copy.copy(u) == u
    assert copy.deepcopy(u) == u


def test_immutable():
    u = uuid4()
    with pytest.raises(TypeError):
        u.int = 1


def test_version_string():
    assert isinstance(uuid4rs.__version__, str)


def test_unique_and_well_formed_across_threads():
    seen = set()
    lock = threading.Lock()

    def work():
        # More than one 4 KiB pool's worth (256 UUIDs) per thread, so refills are exercised.
        xs = [uuid4() for _ in range(50_000)]
        with lock:
            seen.update(xs)

    threads = [threading.Thread(target=work) for _ in range(4)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert len(seen) == 200_000
    assert all(x.version == 4 and x.variant == uuid.RFC_4122 for x in seen)


def test_bit_distribution():
    # Every one of the 122 random bits should be set about half the time.
    n = 20_000
    counts = [0] * 128
    for _ in range(n):
        v = uuid4().int
        for bit in range(128):
            counts[bit] += (v >> bit) & 1
    fixed = {76: 0, 77: 0, 78: 1, 79: 0, 62: 0, 63: 1}  # version 4 and variant 10
    for bit, c in enumerate(counts):
        if bit in fixed:
            assert c == fixed[bit] * n
        else:
            assert 0.45 * n < c < 0.55 * n, (bit, c)


@pytest.mark.skipif(not hasattr(os, "fork"), reason="requires fork()")
def test_forked_child_does_not_reuse_parent_randomness():
    uuid4()  # leave the pool partially consumed before forking
    r, w = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.write(w, b"".join(uuid4().bytes for _ in range(10)))
        os._exit(0)
    os.close(w)
    os.waitpid(pid, 0)
    child = os.read(r, 1000)
    parent = b"".join(uuid4().bytes for _ in range(10))
    assert len(child) == 160
    chunks = lambda b: {b[i : i + 16] for i in range(0, len(b), 16)}
    assert not chunks(child) & chunks(parent)


def test_pydantic_default_factory():
    pydantic = pytest.importorskip("pydantic")

    class Model(pydantic.BaseModel):
        id: uuid.UUID = pydantic.Field(default_factory=uuid4)

    m = Model()
    assert isinstance(m.id, uuid.UUID)
    assert Model.model_validate_json(m.model_dump_json()) == m


def test_uuid4_str_format():
    s = uuid4rs.uuid4_str()
    assert type(s) is str
    assert len(s) == 36
    u = uuid.UUID(s)
    assert str(u) == s  # lowercase, hyphenated: same format as str(uuid.uuid4())
    assert u.version == 4
    assert u.variant == uuid.RFC_4122


def test_uuid4_str_unique():
    xs = {uuid4rs.uuid4_str() for _ in range(100_000)}
    assert len(xs) == 100_000
