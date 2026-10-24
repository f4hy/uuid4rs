"""Compare uuid4() implementations. Run with: uv run --group dev python bench.py"""

import platform
import sys
import timeit
import uuid

import uuid4rs

cases = [
    ("uuid.uuid4()  (stdlib)", uuid.uuid4),
    ("uuid4rs.uuid4()", uuid4rs.uuid4),
]
try:
    import uuid_utils
    import uuid_utils.compat

    cases.insert(1, ("uuid_utils.compat.uuid4()", uuid_utils.compat.uuid4))
    cases.append(("uuid_utils.uuid4()  (not a stdlib UUID)", uuid_utils.uuid4))
except ImportError:
    pass

str_cases = [
    ("str(uuid.uuid4())  (stdlib)", lambda: str(uuid.uuid4())),
    ("uuid4rs.uuid4_str()", uuid4rs.uuid4_str),
]
try:
    import uuid_utils

    str_cases.insert(1, ("str(uuid_utils.uuid4())", lambda: str(uuid_utils.uuid4())))
except ImportError:
    pass
try:
    import ruuid

    str_cases.insert(1, ("ruuid.uuid4()", ruuid.uuid4))
except ImportError:
    pass

print(f"Python {platform.python_version()} on {platform.machine()} {sys.platform}\n")


def run(title, cases):
    print(title)
    base = None
    for name, fn in cases:
        number = 200_000
        best = min(timeit.repeat(fn, number=number, repeat=7)) / number
        base = base or best
        print(f"  {name:42} {best * 1e9:8.0f} ns   {base / best:5.1f}x")
    print()


run("Returning uuid.UUID", cases)
run("Returning str", str_cases)
