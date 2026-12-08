#!/usr/bin/env python3
"""Convert documents, web pages and YouTube links to Markdown with Microsoft MarkItDown.

Usage:
  python3 tensile_markitdown.py <file-or-url> [-o out.md]
  python3 tensile_markitdown.py --check

Converts PDF, Word (.docx), PowerPoint (.pptx), Excel (.xlsx, .xls), EPUB, HTML, CSV, JSON, XML, Jupyter notebooks
and images (EXIF metadata, OCR text when available). A YouTube URL gives the video's title, description and
transcript. Other http(s) URLs are fetched and converted.

MarkItDown (MIT, https://github.com/microsoft/markitdown) lives in Tensile's private environment
(~/.tensile/tools/markitdown). Install it from Tensile: Library > Tools > MarkItDown.

Exit codes: 0 converted, 2 bad arguments or missing file, 3 conversion failed, 4 MarkItDown is not installed.
"""
import argparse
import contextlib
import os
import sys

HOME = os.environ.get("TENSILE_HOME") or os.path.join(os.path.expanduser("~"), ".tensile")
VENV = os.path.join(HOME, "tools", "markitdown")
VENV_PY = os.path.join(VENV, "bin", "python")


def is_youtube(url):
    u = url.lower()
    return any(h in u for h in ("youtube.com/watch", "youtu.be/", "youtube.com/shorts/", "youtube.com/live/"))


def ensure_markitdown():
    """Import MarkItDown, re-running this script with Tensile's private Python when the current one lacks it."""
    try:
        import markitdown  # noqa: F401
        return
    except ImportError:
        pass
    if os.path.exists(VENV_PY) and os.environ.get("TENSILE_MD_REEXEC") != "1":
        os.environ["TENSILE_MD_REEXEC"] = "1"
        os.execv(VENV_PY, [VENV_PY, os.path.abspath(__file__)] + sys.argv[1:])
    sys.stderr.write("MarkItDown is not installed. Install it in Tensile: Library > Tools > MarkItDown.\n")
    sys.exit(4)


def main():
    ap = argparse.ArgumentParser(
        prog="tensile_markitdown.py",
        description="Convert a document, web page or YouTube link to Markdown with Microsoft MarkItDown.",
    )
    ap.add_argument("source", nargs="?", help="a file path, or an http(s) URL (YouTube links give the transcript)")
    ap.add_argument("-o", "--output", help="write the Markdown to this file instead of printing it")
    ap.add_argument("--check", action="store_true", help="print the installed MarkItDown version and exit")
    args = ap.parse_args()

    if not args.check and not args.source:
        ap.print_usage(sys.stderr)
        return 2
    src = args.source or ""
    is_url = src.startswith(("http://", "https://"))
    if src and not is_url and not os.path.exists(src):
        sys.stderr.write(f"No such file: {src}\n")
        return 2

    ensure_markitdown()
    from markitdown import MarkItDown

    if args.check:
        try:
            from importlib.metadata import version
            print(f"MarkItDown {version('markitdown')} ({sys.executable})")
        except Exception:
            print(f"MarkItDown ({sys.executable})")
        return 0

    # Some converters print progress (the YouTube one prints each failed transcript attempt) to stdout; keep that
    # out of the Markdown.
    try:
        with contextlib.redirect_stdout(sys.stderr):
            result = MarkItDown(enable_plugins=False).convert(src)
    except Exception as e:  # MarkItDown raises its own exception types per format
        sys.stderr.write(f"Could not convert {src}: {type(e).__name__}: {e}\n")
        return 3
    text = (result.text_content or "").strip() + "\n"
    if is_url and is_youtube(src) and "### Transcript" not in text:
        text += "\n> No transcript: YouTube didn't return one for this video (none published, or YouTube is limiting requests from this network).\n"
    if args.output:
        out = os.path.abspath(args.output)
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with open(out, "w", encoding="utf-8") as f:
            f.write(text)
        print(f"Wrote {len(text)} characters of Markdown to {args.output}")
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
