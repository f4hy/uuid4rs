import uuid

__version__: str

def uuid4() -> uuid.UUID:
    """Generate a random UUID (version 4) as a stdlib ``uuid.UUID``."""

def uuid4_str() -> str:
    """Generate a random UUID (version 4) as a string, formatted like ``str(uuid.uuid4())``."""
