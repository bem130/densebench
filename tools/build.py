"""Build the book and identify the exact checkout in its static HTML."""

from pathlib import Path
import os
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "book"
REPO = "https://github.com/bem130/densebench"


def version():
    head = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "HEAD"],
                          cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)
    if os.getenv("GITHUB_ACTIONS") and (not head or head != os.environ["GITHUB_SHA"] or dirty):
        raise RuntimeError("The checkout differs from the requested commit")
    if not head or dirty:
        return '<span class="build-id">編集中</span>'
    return (f'<a class="build-id" title="{head}" aria-label="コミット {head}" '
            f'href="{REPO}/commit/{head}">{head[:9]}</a>')


def build():
    stamp = version()
    subprocess.run(["mdbook", "build"], cwd=ROOT, check=True)
    for page in BOOK.rglob("*.html"):
        if page == BOOK / "toc.html":
            continue
        if page == BOOK / "lab/index.html":
            marker = '<span id="version">'
        else:
            marker = '<div class="right-buttons">'
        html = page.read_text(encoding="utf-8")
        if html.count(marker) != 1:
            raise RuntimeError(f"Missing or ambiguous version target in {page}")
        page.write_text(html.replace(marker, marker + stamp), encoding="utf-8")


if __name__ == "__main__":
    build()
