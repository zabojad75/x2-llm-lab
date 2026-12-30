"""Reference implementation — port this behavior faithfully to Rust."""
import re

_UNITS = {"d": 86400, "h": 3600, "m": 60, "s": 1}
_TOKEN = re.compile(r"\s*(\d+)\s*([dhmsDHMS])")


def parse_duration(text: str) -> int:
    """Parse a duration string into total seconds.

    - Empty / whitespace-only input returns 0.
    - One or more <integer><unit> tokens, optionally separated by whitespace.
    - Units are case-insensitive: d, h, m, s. Order is free; duplicate units accumulate.
    - Anything else raises ValueError.
    """
    if text is None:
        raise ValueError("missing input")
    s = text.strip()
    if s == "":
        return 0
    total = 0
    pos = 0
    for m in _TOKEN.finditer(s):
        if m.start() != pos:
            raise ValueError(f"invalid duration: {text!r}")
        total += int(m.group(1)) * _UNITS[m.group(2).lower()]
        pos = m.end()
    if pos != len(s) or pos == 0:
        raise ValueError(f"invalid duration: {text!r}")
    return total


def format_duration(seconds: int) -> str:
    """Format non-negative integer seconds into the compact canonical form.

    - Negative input raises ValueError.
    - Zero returns "0s".
    - Largest units first (d, h, m, s), zero components omitted, no separators,
      e.g. 90061 -> "1d1h1m1s".
    """
    if not isinstance(seconds, int) or isinstance(seconds, bool):
        raise ValueError("seconds must be an integer")
    if seconds < 0:
        raise ValueError("seconds must be non-negative")
    if seconds == 0:
        return "0s"
    out = []
    for unit, size in (("d", 86400), ("h", 3600), ("m", 60), ("s", 1)):
        q, seconds = divmod(seconds, size)
        if q:
            out.append(f"{q}{unit}")
    return "".join(out)
