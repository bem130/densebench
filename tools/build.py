"""Build the book and identify the exact checkout in its static HTML."""

from html import escape, unescape
from pathlib import Path
import os
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "book"
REPO = "https://github.com/bem130/densebench"
SITE = "https://bem130.github.io/densebench/"
NAME = "Densebench Design System"


def metadata(html, path):
    """Add static previews so link crawlers need not execute JavaScript."""
    title = unescape(html.split("<title>", 1)[1].split("</title>", 1)[0])
    if path == "lab/index.html":
        description = "波形、数値表、Markdown を並べ、画面の分割、配置換え、最大化、配色の切替を試せる操作見本。"
    else:
        main = html.split("<main>", 1)[1]
        paragraph = main.split("<p>", 1)[1].split("</p>", 1)[0]
        description = " ".join(unescape(re.sub(r"<[^>]+>", "", paragraph)).split())
    url = SITE + path.removesuffix("index.html")
    props = {
        "title": NAME if path == "index.html" else title,
        "description": description,
        "type": "website" if path in ("index.html", "lab/index.html") else "article",
        "site_name": NAME,
        "locale": "ja_JP",
        "url": url,
    }
    tags = [f'<link rel="canonical" href="{escape(url)}">']
    tags.extend(f'<meta property="og:{key}" content="{escape(value)}">'
                for key, value in props.items())
    html = html.replace('<meta name="description" content="">', '')
    tags.append(f'<meta name="description" content="{escape(description)}">')
    return html.replace("</title>", "</title>\n" + "\n".join(tags), 1)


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
        if page.name != "404.html":
            html = metadata(html, page.relative_to(BOOK).as_posix())
        page.write_text(html.replace(marker, marker + stamp), encoding="utf-8")


if __name__ == "__main__":
    build()
