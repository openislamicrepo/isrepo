"""Search, download and convert Islamic scholarly works from the Open Islamic Repo."""

from __future__ import annotations

import json
import signal
import sys
from pathlib import Path
from typing import Any

from . import _isrepo
from ._isrepo import __version__

__all__ = ["search", "work", "sources", "fetch", "export", "cite", "update", "app", "__version__"]


def search(
    query: str = "",
    *,
    category: str | None = None,
    language: str | None = None,
    author: str | None = None,
    source: str | None = None,
    title: str | None = None,
    imprint: str | None = None,
    died: str | int | None = None,
    died_ce: str | int | None = None,
    corrected: bool = False,
    saved: bool = False,
    sort: str = "relevance",
) -> list[dict[str, Any]]:
    """Works matching every word of the query, best first. An empty query lists all works.

    The query may be an ID. "A phrase" in double quotes is found as it is, a -word is left out.
    Works in Open Islamic Repo come before those of other repositories.

    `category`, `language` and `source` take several values with commas between them; `source` may
    be "oir". `imprint` looks for words of the printed edition: publisher, editor, place or year.
    `died` and `died_ce` are the years in which the author died, Hijri and Common Era: 256,
    "150-300", "300-" or "-150". `corrected` leaves out raw OCR, `saved` keeps to texts on this
    computer. `sort` is "relevance", "oldest", "newest", "title", "author" or "longest".
    """
    years = [None if y is None else str(y) for y in (died, died_ce)]
    return json.loads(
        _isrepo.search(
            query, category, language, author, source, title, imprint, *years, corrected, saved, sort
        )
    )


def work(key: str | int) -> dict[str, Any]:
    """One work by ID ("oir-000023" or 23), slug or upstream ID. Raises LookupError."""
    return json.loads(_isrepo.work(str(key)))


def sources() -> list[dict[str, Any]]:
    """The archives the catalog draws on."""
    return json.loads(_isrepo.sources())


def fetch(key: str | int, *, edition: int | None = None, language: str | None = None) -> Path:
    """Download a text, check its SHA-256 and return the path of the local copy.

    With `language`, the first edition in it, from another repository if ours has none.
    """
    return Path(_isrepo.fetch(str(key), edition, language))


def export(
    key: str | int,
    format: str,
    *,
    edition: int | None = None,
    language: str | None = None,
    links: bool = True,
    ids: bool = True,
    pages: bool = False,
) -> str:
    """Convert a text to "txt", "md", "json" or "csv" and return the result."""
    return _isrepo.convert(str(key), format, edition, language, links, ids, pages)


def cite(
    key: str | int,
    style: str = "apa",
    *,
    page: str | int | None = None,
    number: str | int | None = None,
    names: str = "en",
    edition: int | None = None,
    language: str | None = None,
) -> dict[str, str]:
    """A citation: "note" for the text or a footnote, "entry" for the bibliography.

    `style` is "apa", "chicago", "mla", "isnad", "bibtex" or "ris"; the last two have only an entry.
    `page` is 23 or "1/23" for a page of a volume, `number` that of a hadith, or "2:255" for a verse.
    `names` is "tr" for Turkish spellings and "ar" for Arabic script.
    """
    place = [None if p is None else str(p) for p in (page, number)]
    note, entry = _isrepo.cite(str(key), style, *place, names, edition, language)
    return {"note": note, "entry": entry}


def update() -> tuple[bool, str]:
    """Download the latest catalog. Returns whether it was newer, and its version."""
    return _isrepo.update()


def _python() -> str:
    """The interpreter for a shortcut: on Windows the one that opens no console."""
    program = Path(sys.executable or "")
    quiet = program.with_name("pythonw.exe") if program.name else program
    return str(quiet if sys.platform == "win32" and quiet.is_file() else program)


def main() -> None:
    # Python would only take note of Ctrl+C while the program runs.
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    sys.exit(_isrepo.main(["isr", *sys.argv[1:]], _python()))


def app() -> None:
    """Open the desktop app and return when its window is closed."""
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    sys.exit(_isrepo.main(["isr", "app"], _python()))
