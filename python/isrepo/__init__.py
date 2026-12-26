"""Search, download and convert Islamic scholarly works from the Open Islamic Repo."""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

from . import _isrepo
from ._isrepo import __version__

__all__ = ["search", "work", "sources", "fetch", "export", "update", "__version__"]


def search(
    query: str = "",
    *,
    category: str | None = None,
    language: str | None = None,
    author: str | None = None,
) -> list[dict[str, Any]]:
    """Works matching every word of the query, best first. An empty query lists all works."""
    return json.loads(_isrepo.search(query, category, language, author))


def work(key: str | int) -> dict[str, Any]:
    """One work by ID ("oir-000023" or 23), slug or upstream ID. Raises LookupError."""
    return json.loads(_isrepo.work(str(key)))


def sources() -> list[dict[str, Any]]:
    """The archives the catalog draws on."""
    return json.loads(_isrepo.sources())


def fetch(key: str | int, *, edition: int | None = None) -> Path:
    """Download a text, check its SHA-256 and return the path of the local copy."""
    return Path(_isrepo.fetch(str(key), edition))


def export(
    key: str | int,
    format: str,
    *,
    edition: int | None = None,
    links: bool = True,
    ids: bool = True,
    pages: bool = False,
) -> str:
    """Convert a text to "txt", "md", "json" or "csv" and return the result."""
    return _isrepo.convert(str(key), format, edition, links, ids, pages)


def update() -> tuple[bool, str]:
    """Download the latest catalog. Returns whether it was newer, and its version."""
    return _isrepo.update()


def main() -> None:
    sys.exit(_isrepo.main(["isr", *sys.argv[1:]]))
