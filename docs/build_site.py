#!/usr/bin/env python3
"""Build the docs site into docs/_site from the human markdown in docs/."""

import html
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "_site"
REPO = ROOT.parent
SITE = "https://jasenmichael.github.io/stackr"

NAV = [
    ("guide.html", "Guide"),
    ("desktop.html", "Desktop"),
    ("skills.html", "Skills"),
    ("development.html", "Development"),
    ("docker.html", "Docker"),
    ("release.html", "Release"),
    ("changelog.html", "Changelog"),
]

PAGES = [
    (ROOT / "guide.md", "guide.html"),
    (ROOT / "desktop.md", "desktop.html"),
    (ROOT / "skills.md", "skills.html"),
    (ROOT / "development.md", "development.html"),
    (ROOT / "docker.md", "docker.html"),
    (ROOT / "release.md", "release.html"),
    (REPO / "CHANGELOG.md", "changelog.html"),
]


def inline(text: str) -> str:
    text = html.escape(text)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    text = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(
        r"\[([^\]]+)\]\(([^)]+)\)",
        lambda m: f'<a href="{rewrite_href(m.group(2))}">{m.group(1)}</a>',
        text,
    )
    return text


def rewrite_href(href: str) -> str:
    name = href.split("/")[-1]
    mapping = {
        "guide.md": "guide.html",
        "desktop.md": "desktop.html",
        "skills.md": "skills.html",
        "development.md": "development.html",
        "docker.md": "docker.html",
        "release.md": "release.html",
        "CHANGELOG.md": "changelog.html",
        "README.md": "index.html",
    }
    return mapping.get(name, href)


def markdown_to_html(src: str) -> str:
    lines = src.splitlines()
    out = []
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("```"):
            lang = html.escape(line[3:].strip())
            buf = []
            i += 1
            while i < len(lines) and not lines[i].startswith("```"):
                buf.append(html.escape(lines[i]))
                i += 1
            klass = f' class="lang-{lang}"' if lang else ""
            out.append(f"<pre{klass}><code>{chr(10).join(buf)}</code></pre>")
            i += 1
            continue
        if line.startswith("|") and i + 1 < len(lines) and re.match(r"^\|[-| :]+\|$", lines[i + 1]):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(lines[i])
                i += 1
            out.append(table(rows))
            continue
        if line.startswith("#"):
            level = len(line) - len(line.lstrip("#"))
            level = min(level, 4)
            out.append(f"<h{level}>{inline(line[level:].strip())}</h{level}>")
            i += 1
            continue
        if re.match(r"^[-*] ", line):
            items = []
            while i < len(lines) and re.match(r"^[-*] ", lines[i]):
                items.append(f"<li>{inline(lines[i][2:])}</li>")
                i += 1
            out.append("<ul>" + "".join(items) + "</ul>")
            continue
        if re.match(r"^\d+\. ", line):
            items = []
            while i < len(lines) and re.match(r"^\d+\. ", lines[i]):
                items.append(f"<li>{inline(re.sub(r'^[0-9]+\\. ', '', lines[i]))}</li>")
                i += 1
            out.append("<ol>" + "".join(items) + "</ol>")
            continue
        if not line.strip():
            i += 1
            continue
        para = [line]
        i += 1
        while i < len(lines) and lines[i].strip() and not lines[i].startswith(("#", "```", "|", "- ", "* ")) and not re.match(r"^\d+\. ", lines[i]):
            para.append(lines[i])
            i += 1
        out.append(f"<p>{inline(' '.join(para))}</p>")
    return "\n".join(out)


def table(rows: list[str]) -> str:
    def cells(row: str) -> list[str]:
        parts: list[str] = []
        buf: list[str] = []
        text = row.strip()
        if text.startswith("|"):
            text = text[1:]
        if text.endswith("|"):
            text = text[:-1]
        i = 0
        while i < len(text):
            if text[i] == "\\" and i + 1 < len(text):
                buf.append(text[i + 1])
                i += 2
                continue
            if text[i] == "|":
                parts.append("".join(buf).strip())
                buf = []
                i += 1
                continue
            buf.append(text[i])
            i += 1
        parts.append("".join(buf).strip())
        return parts

    head = cells(rows[0])
    body = [cells(r) for r in rows[2:]]
    th = "".join(f"<th>{inline(c)}</th>" for c in head)
    trs = []
    for row in body:
        trs.append("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in row) + "</tr>")
    return f"<table><thead><tr>{th}</tr></thead><tbody>{''.join(trs)}</tbody></table>"


def shell(title: str, body: str, current: str | None) -> str:
    links = []
    for href, label in [("index.html", "Home"), *NAV]:
        mark = ' aria-current="page"' if href == current else ""
        links.append(f'<a href="{href}"{mark}>{label}</a>')
    nav = f'<a class="word" href="index.html">stackr<span>.</span></a><nav class="nav-links">{"".join(links)}</nav>'
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}</title>
<meta name="description" content="stackr installs, updates, and removes the tools on your machine from a folder of Markdown files.">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=Instrument+Sans:wght@450;550;650&display=swap" rel="stylesheet">
<link rel="stylesheet" href="site.css">
<link rel="icon" href="favicon.svg" type="image/svg+xml">
</head>
<body>
<header class="nav">{nav}</header>
{body}
<footer class="foot">stackr · MIT OR Apache-2.0 · <a href="https://github.com/jasenmichael/stackr">GitHub</a></footer>
</body>
</html>
"""


def home() -> str:
    body = """
<section class="hero">
  <p class="kicker">user-level tool manager</p>
  <h1>Your tools,<br>declared.</h1>
  <p class="lede">stackr installs, updates, and removes programs from a folder of small Markdown files in your home directory. One CLI. A Linux window that runs that CLI.</p>
  <form class="install">
    <input type="radio" name="how" id="shell" checked>
    <label for="shell">Shell</label>
    <input type="radio" name="how" id="npm">
    <label for="npm">npm</label>
    <input type="radio" name="how" id="cargo">
    <label for="cargo">Cargo</label>
    <pre class="shell"><span class="prompt">$</span> curl -fsSL https://jasenmichael.github.io/stackr/install.sh | sh</pre>
    <pre class="npm"><span class="prompt">$</span> npm i -g @jasenmichael/stackr</pre>
    <pre class="cargo"><span class="prompt">$</span> cargo install --git https://github.com/jasenmichael/stackr stackr</pre>
  </form>
</section>
<section class="grid">
  <article class="card"><h2>One file per tool</h2><p>An app is a Markdown file with a little YAML on top. Enable it and stackr installs it into your home directory. No sudo for the tools that can live there.</p></article>
  <article class="card"><h2>The window is the CLI</h2><p><code>stackr gui</code> downloads the Linux desktop from the same release and opens it. The window runs <code>stackr</code>. It does not install tools by itself.</p></article>
  <article class="card"><h2>Signed releases</h2><p>Every release is a tag chosen from the commit messages. The checksums are signed. <code>stackr update stackr</code> checks that signature before it replaces the binary.</p></article>
</section>
"""
    return shell("stackr", body, "index.html")


def doc_page(title: str, content: str, current: str) -> str:
    side = []
    for href, label in NAV:
        mark = ' aria-current="page"' if href == current else ""
        side.append(f'<a href="{href}"{mark}>{label}</a>')
    body = f'<div class="layout"><nav class="side">{"".join(side)}</nav><article class="doc">{content}</article></div>'
    return shell(f"{title} · stackr", body, current)


def main() -> None:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir()
    shutil.copy(ROOT / "site.css", OUT / "site.css")
    (OUT / "favicon.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="6" fill="#09090b"/><text x="5" y="23" fill="#d6ff4a" font-family="monospace" font-size="18">s.</text></svg>\n',
        encoding="utf-8",
    )
    (OUT / "index.html").write_text(home(), encoding="utf-8")
    for src, name in PAGES:
        text = src.read_text(encoding="utf-8")
        heading = next((ln[2:].strip() for ln in text.splitlines() if ln.startswith("# ")), name)
        (OUT / name).write_text(doc_page(heading, markdown_to_html(text), name), encoding="utf-8")
    (OUT / ".nojekyll").write_text("", encoding="utf-8")
    subprocess.run(
        ["sh", str(REPO / "scripts/build-install-sh.sh"), str(OUT / "install.sh")],
        cwd=REPO,
        check=True,
    )
    print(f"wrote {OUT} ({SITE})")


if __name__ == "__main__":
    main()
