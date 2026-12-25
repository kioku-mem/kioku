#!/usr/bin/env python3
"""Zero-dependency static site builder for Kioku (GitHub Pages).

Reads Cargo.toml, docs/, and CHANGELOG.md from the repository root and writes
a static HTML site with the landing page, full documentation library, and
changelog. Uses only the Python 3 standard library.
"""

from __future__ import annotations

import argparse
import html
import posixpath
import re
import shutil
from dataclasses import dataclass
from pathlib import Path

REPO_URL = "https://github.com/kioku-mem/kioku"
RAW_URL = "https://raw.githubusercontent.com/kioku-mem/kioku/main"


@dataclass
class PageMeta:
    section: str
    slug: str
    title: str
    summary: str
    src: Path
    route: str


@dataclass
class SectionMeta:
    slug: str
    title: str
    summary: str
    src: Path
    route: str
    pages: list[PageMeta]


def read_version(root: Path) -> str:
    text = (root / "Cargo.toml").read_text(encoding="utf-8")
    in_pkg = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_pkg = stripped in ("[workspace.package]", "[package]")
        elif in_pkg:
            match = re.match(r'^version\s*=\s*"([^"]+)"', stripped)
            if match:
                return match.group(1)
    return "0.2.1"


def slugify(text: str, seen: dict[str, int]) -> str:
    plain = re.sub(r"`([^`]*)`", r"\1", text)
    plain = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", plain)
    plain = plain.lower()
    plain = re.sub(r"[^a-z0-9\s-]", "", plain)
    slug = re.sub(r"\s+", "-", plain.strip())
    slug = re.sub(r"-+", "-", slug) or "section"
    count = seen.get(slug, 0)
    seen[slug] = count + 1
    return slug if count == 0 else f"{slug}-{count}"


def first_title_and_summary(path: Path) -> tuple[str, str]:
    lines = path.read_text(encoding="utf-8").splitlines()
    title = path.stem.replace("-", " ").title()
    summary = ""
    i = 0
    while i < len(lines) and not lines[i].strip():
        i += 1
    if i < len(lines) and lines[i].startswith("# "):
        title = lines[i][2:].strip()
        i += 1
    while i < len(lines) and not lines[i].strip():
        i += 1
    para: list[str] = []
    while i < len(lines) and lines[i].strip() and not lines[i].startswith(("#", "-", "*", "|", "`")):
        para.append(lines[i].strip())
        i += 1
    if para:
        summary = " ".join(para)
    return title, summary


def parse_index_entries(index_path: Path) -> list[tuple[str, str, str]]:
    """Returns [(title, target_rel, desc)] from '- [Title](file.md): desc' lines."""
    entries: list[tuple[str, str, str]] = []
    for line in index_path.read_text(encoding="utf-8").splitlines():
        match = re.match(r"^-\s+\[([^\]]+)\]\(([^)]+)\)\s*:?\s*(.*)$", line.strip())
        if match:
            entries.append((match.group(1).strip(), match.group(2).strip(), match.group(3).strip()))
    return entries


def discover_docs(root: Path) -> list[SectionMeta]:
    docs_root = root / "docs"
    sections: list[SectionMeta] = []
    for title, rel, desc in parse_index_entries(docs_root / "README.md"):
        sec_index = (docs_root / rel).resolve()
        sec_slug = sec_index.parent.name
        sec_title, sec_summary = first_title_and_summary(sec_index)
        pages: list[PageMeta] = []
        for p_title, p_rel, p_desc in parse_index_entries(sec_index):
            page_path = (sec_index.parent / p_rel).resolve()
            p_slug = page_path.stem
            pt, ps = first_title_and_summary(page_path)
            pages.append(
                PageMeta(
                    section=sec_slug,
                    slug=p_slug,
                    title=p_title or pt,
                    summary=p_desc or ps,
                    src=page_path,
                    route=f"/docs/{sec_slug}/{p_slug}/",
                )
            )
        sections.append(
            SectionMeta(
                slug=sec_slug,
                title=title or sec_title,
                summary=desc or sec_summary,
                src=sec_index,
                route=f"/docs/{sec_slug}/",
                pages=pages,
            )
        )
    return sections


def make_url(base: str, route: str) -> str:
    if not route.startswith("/"):
        return route
    if not base:
        return route
    return f"{base.rstrip('/')}{route}"


def build_link_resolver(root: Path, sections: list[SectionMeta], base: str):
    page_routes: dict[str, str] = {"docs/README.md": "/docs/", "CHANGELOG.md": "/changelog/"}
    for sec in sections:
        rel_sec = sec.src.relative_to(root).as_posix()
        page_routes[rel_sec] = sec.route
        for page in sec.pages:
            rel_page = page.src.relative_to(root).as_posix()
            page_routes[rel_page] = page.route

    def resolve(src_rel: str, target: str) -> str:
        if target.startswith(("#", "http://", "https://", "mailto:")):
            return target
        path_part, _, frag = target.partition("#")
        anchor = f"#{frag}" if frag else ""
        if not path_part:
            return anchor
        src_dir = posixpath.dirname(src_rel)
        joined = posixpath.normpath(posixpath.join(src_dir, path_part))
        if joined in page_routes:
            return make_url(base, page_routes[joined]) + anchor
        if joined == "README.md":
            return make_url(base, "/") + anchor
        if (root / joined).exists():
            return f"{REPO_URL}/blob/main/{joined}{anchor}"
        return target

    return resolve


def render_inline(text: str, resolve_link) -> str:
    """Converts inline code, links, bold, and italic into safe HTML."""
    tokens: list[str] = []

    def stash(snippet: str) -> str:
        idx = len(tokens)
        tokens.append(snippet)
        return f"\x00T{idx}\x00"

    def repl_code(match: re.Match[str]) -> str:
        return stash(f"<code>{html.escape(match.group(1))}</code>")

    text = re.sub(r"`([^`]+)`", repl_code, text)

    def repl_link(match: re.Match[str]) -> str:
        label = render_inline_no_links(match.group(1), tokens)
        href = resolve_link(match.group(2).strip())
        extra = ' target="_blank" rel="noopener noreferrer"' if href.startswith("http") else ""
        return stash(f'<a href="{html.escape(href, quote=True)}"{extra}>{label}</a>')

    text = re.sub(r"\[([^\]]+)\]\(([^)]+)\)", repl_link, text)
    escaped = render_inline_no_links(text, tokens)
    return re.sub(r"\x00T(\d+)\x00", lambda m: tokens[int(m.group(1))], escaped)


def render_inline_no_links(text: str, tokens: list[str]) -> str:
    escaped = html.escape(text, quote=False)
    escaped = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", escaped)
    escaped = re.sub(r"(?<!\*)\*([^*]+)\*(?!\*)", r"<em>\1</em>", escaped)
    return re.sub(r"\x00T(\d+)\x00", lambda m: tokens[int(m.group(1))], escaped)


def split_table_row(line: str) -> list[str]:
    inner = line.strip()
    if inner.startswith("|"):
        inner = inner[1:]
    if inner.endswith("|"):
        inner = inner[:-1]
    cells: list[str] = []
    cur: list[str] = []
    i = 0
    while i < len(inner):
        if inner[i] == "\\" and i + 1 < len(inner) and inner[i + 1] == "|":
            cur.append("|")
            i += 2
        elif inner[i] == "|":
            cells.append("".join(cur).strip())
            cur = []
            i += 1
        else:
            cur.append(inner[i])
            i += 1
    cells.append("".join(cur).strip())
    return cells


def is_table_sep(line: str) -> bool:
    stripped = line.strip()
    if "|" not in stripped:
        return False
    cells = split_table_row(stripped)
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c.strip()) for c in cells)


def render_code_block(code: str, lang: str) -> str:
    copyable = lang.lower() in ("sh", "bash", "shell", "zsh", "powershell", "ps1")
    cls = f' class="language-{html.escape(lang, quote=True)}"' if lang else ""
    btn = '<button class="copy-btn" type="button" data-copy>Copy</button>' if copyable else ""
    return f'<div class="code-wrap">{btn}<pre><code{cls}>{html.escape(code)}</code></pre></div>'


def render_markdown(md: str, resolve_link) -> tuple[str, list[tuple[int, str, str]]]:
    """Returns (html_body, toc_entries[(level, id, plain_title)])."""
    lines = md.splitlines()
    out: list[str] = []
    toc: list[tuple[int, str, str]] = []
    seen_ids: dict[str, int] = {}
    i = 0
    n = len(lines)

    def render_list(start: int, base_indent: int, ordered: bool) -> int:
        tag = "ol" if ordered else "ul"
        pat = re.compile(r"^(\s*)(\d+)\.\s+(.*)$") if ordered else re.compile(r"^(\s*)[-*+]\s+(.*)$")
        out.append(f"<{tag}>")
        idx = start
        while idx < n:
            line = lines[idx]
            if not line.strip():
                look = idx + 1
                while look < n and not lines[look].strip():
                    look += 1
                if look < n and pat.match(lines[look]) and len(pat.match(lines[look]).group(1)) == base_indent:
                    idx = look
                    continue
                break
            match = pat.match(line)
            if not match or len(match.group(1)) != base_indent:
                break
            first_text = match.group(3) if ordered else match.group(2)
            idx += 1
            item_chunks: list[str] = [first_text.strip()]
            extra_blocks: list[str] = []
            while idx < n:
                nxt = lines[idx]
                if not nxt.strip():
                    look = idx + 1
                    while look < n and not lines[look].strip():
                        look += 1
                    if look >= n:
                        idx = look
                        break
                    nxt_indent = len(lines[look]) - len(lines[look].lstrip(" "))
                    if nxt_indent > base_indent:
                        idx = look
                        continue
                    break
                nxt_indent = len(nxt) - len(nxt.lstrip(" "))
                if nxt_indent <= base_indent:
                    break
                stripped = nxt.strip()
                if stripped.startswith("```"):
                    lang = stripped[3:].strip()
                    idx += 1
                    code_lines: list[str] = []
                    while idx < n and not lines[idx].strip().startswith("```"):
                        raw = lines[idx]
                        code_lines.append(raw[nxt_indent:] if len(raw) >= nxt_indent and raw[:nxt_indent].isspace() else raw)
                        idx += 1
                    if idx < n:
                        idx += 1
                    extra_blocks.append(render_code_block("\n".join(code_lines), lang))
                elif re.match(r"^[-*+]\s+", stripped):
                    sub_out_len = len(out)
                    idx = render_list(idx, nxt_indent, False)
                    extra_blocks.extend(out[sub_out_len:])
                    del out[sub_out_len:]
                elif re.match(r"^\d+\.\s+", stripped):
                    sub_out_len = len(out)
                    idx = render_list(idx, nxt_indent, True)
                    extra_blocks.extend(out[sub_out_len:])
                    del out[sub_out_len:]
                else:
                    item_chunks.append(stripped)
                    idx += 1
            # Joined before rendering: code, links and bold may start on one line and end on the next.
            body = render_inline(" ".join(item_chunks), resolve_link)
            if extra_blocks:
                out.append(f"<li><p>{body}</p>{''.join(extra_blocks)}</li>")
            else:
                out.append(f"<li>{body}</li>")
        out.append(f"</{tag}>")
        return idx

    while i < n:
        line = lines[i]
        stripped = line.strip()
        if not stripped:
            i += 1
            continue

        if stripped.startswith("```"):
            lang = stripped[3:].strip()
            i += 1
            code_lines = []
            while i < n and not lines[i].strip().startswith("```"):
                code_lines.append(lines[i])
                i += 1
            if i < n:
                i += 1
            out.append(render_code_block("\n".join(code_lines), lang))
            continue

        heading = re.match(r"^(#{1,4})\s+(.*)$", stripped)
        if heading:
            level = len(heading.group(1))
            raw_title = heading.group(2).strip()
            hid = slugify(raw_title, seen_ids)
            plain_title = re.sub(r"`([^`]*)`", r"\1", raw_title)
            if level in (2, 3):
                toc.append((level, hid, plain_title))
            rendered = render_inline(raw_title, resolve_link)
            out.append(f'<h{level} id="{hid}">{rendered}</h{level}>')
            i += 1
            continue

        if re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", stripped):
            out.append("<hr>")
            i += 1
            continue

        if stripped.startswith(">"):
            quote_lines: list[str] = []
            while i < n and lines[i].strip().startswith(">"):
                quote_lines.append(re.sub(r"^>\s?", "", lines[i].strip()))
                i += 1
            inner_html, _ = render_markdown("\n".join(quote_lines), resolve_link)
            out.append(f"<blockquote>{inner_html}</blockquote>")
            continue

        if "|" in stripped and i + 1 < n and is_table_sep(lines[i + 1]):
            headers = split_table_row(stripped)
            i += 2
            rows: list[list[str]] = []
            while i < n and lines[i].strip() and "|" in lines[i]:
                rows.append(split_table_row(lines[i]))
                i += 1
            th = "".join(f"<th>{render_inline(c, resolve_link)}</th>" for c in headers)
            body_rows = []
            for row in rows:
                padded = row + [""] * max(0, len(headers) - len(row))
                tds = "".join(f"<td>{render_inline(c, resolve_link)}</td>" for c in padded[: len(headers)])
                body_rows.append(f"<tr>{tds}</tr>")
            out.append(
                f'<div class="table-scroll"><table><thead><tr>{th}</tr></thead>'
                f'<tbody>{"".join(body_rows)}</tbody></table></div>'
            )
            continue

        if re.match(r"^[-*+]\s+", stripped):
            indent = len(line) - len(line.lstrip(" "))
            i = render_list(i, indent, False)
            continue

        if re.match(r"^\d+\.\s+", stripped):
            indent = len(line) - len(line.lstrip(" "))
            i = render_list(i, indent, True)
            continue

        para_lines = [stripped]
        i += 1
        while i < n:
            nxt = lines[i].strip()
            if (
                not nxt
                or nxt.startswith(("#", "```", ">"))
                or re.match(r"^[-*+]\s+", nxt)
                or re.match(r"^\d+\.\s+", nxt)
                or ("|" in nxt and i + 1 < n and is_table_sep(lines[i + 1]))
            ):
                break
            para_lines.append(nxt)
            i += 1
        out.append(f'<p>{render_inline(" ".join(para_lines), resolve_link)}</p>')

    return "\n".join(out), toc


def layout_page(
    *,
    title: str,
    description: str,
    body: str,
    base: str,
    active_nav: str,
    version: str,
) -> str:
    def nav_attr(key: str) -> str:
        return ' aria-current="page"' if active_nav == key else ""

    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{html.escape(title)}</title>
  <meta name="description" content="{html.escape(description, quote=True)}">
  <link rel="icon" type="image/svg+xml" href="{make_url(base, '/assets/favicon.svg')}">
  <link rel="stylesheet" href="{make_url(base, '/assets/style.css')}">
</head>
<body>
  <a class="skip-link" href="#main">Skip to content</a>
  <header class="site-header">
    <div class="header-inner">
      <a class="brand" href="{make_url(base, '/')}">
        <img src="{make_url(base, '/assets/kioku-mark.svg')}" alt="" width="30" height="23">
        <span>kioku</span>
      </a>
      <nav class="nav-links" aria-label="Main navigation">
        <a href="{make_url(base, '/docs/')}"{nav_attr('docs')}>Docs</a>
        <a href="{make_url(base, '/changelog/')}"{nav_attr('changelog')}>Changelog</a>
        <a href="{REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
      </nav>
    </div>
  </header>
  <main id="main">
{body}
  </main>
  <footer class="site-footer">
    <div class="footer-inner">
      <div>Kioku {html.escape(version)} &middot; Apache-2.0 &middot; Built in Rust with embedded SQLite.</div>
      <div class="footer-links">
        <a href="{make_url(base, '/docs/')}">Documentation</a>
        <a href="{make_url(base, '/changelog/')}">Changelog</a>
        <a href="{REPO_URL}/blob/main/SECURITY.md" target="_blank" rel="noopener noreferrer">Security</a>
        <a href="{REPO_URL}" target="_blank" rel="noopener noreferrer">Source on GitHub</a>
      </div>
    </div>
  </footer>
  <script src="{make_url(base, '/assets/site.js')}" defer></script>
</body>
</html>
"""


def build_sidebar(sections: list[SectionMeta], current_route: str, base: str) -> str:
    parts: list[str] = []
    for sec in sections:
        items = []
        for page in sec.pages:
            cur = ' aria-current="page"' if page.route == current_route else ""
            items.append(f'<li><a href="{make_url(base, page.route)}"{cur}>{html.escape(page.title)}</a></li>')
        sec_cur = ' aria-current="page"' if sec.route == current_route else ""
        parts.append(
            f'<div class="nav-section">'
            f'<a class="nav-section-title" href="{make_url(base, sec.route)}"{sec_cur}>{html.escape(sec.title)}</a>'
            f'<ul>{"".join(items)}</ul></div>'
        )
    return "\n".join(parts)


def build_toc(toc: list[tuple[int, str, str]]) -> str:
    if not toc:
        return ""
    items = []
    for level, hid, title in toc:
        cls = ' class="toc-h3"' if level == 3 else ""
        items.append(f'<li{cls}><a href="#{html.escape(hid, quote=True)}">{html.escape(title)}</a></li>')
    return (
        '<aside class="docs-toc" aria-label="On this page">'
        '<p class="docs-toc-title">On this page</p>'
        f'<ul>{"".join(items)}</ul>'
        "</aside>"
    )


def build_home(root: Path, sections: list[SectionMeta], version: str, base: str, resolve) -> str:
    changelog_text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    first_section = re.search(r"(^##\s+[^\n]+\n.*?)(?=^##\s+|\Z)", changelog_text, re.M | re.S)
    latest_md = first_section.group(1).strip() if first_section else ""
    latest_html, _ = render_markdown(latest_md, lambda t: resolve("CHANGELOG.md", t))

    sec_cards = "\n".join(
        f'<a class="card card-link" href="{make_url(base, sec.route)}">'
        f"<h3>{html.escape(sec.title)}</h3>"
        f"<p>{html.escape(sec.summary)}</p></a>"
        for sec in sections
    )

    body = f"""    <section class="band hero">
      <div>
        <div class="meta-pill"><span class="dot"></span><span>v{html.escape(version)} &middot; Apache-2.0 &middot; Rust + SQLite</span></div>
        <h1>Change what your agents know without losing what they knew.</h1>
        <p class="hero-lead">Local-first memory for AI coding agents. Give each project its own drawer, and decide which drawers each agent sees. When a fact changes, the new one supersedes it and the old one stays in the history.</p>
        <div class="code-wrap">
          <button class="copy-btn" type="button" data-copy>Copy</button>
          <pre><code>curl -fsSL {RAW_URL}/install.sh | sh</code></pre>
        </div>
        <p class="hero-tech">One line on Linux and macOS (<a href="#install">Windows, or preview first</a>). It connects Claude Code, Antigravity, OpenCode, Codex, and seven more tools. One binary, one local SQLite file, no network calls on its own.</p>
        <div class="hero-actions">
          <a class="btn btn-primary" href="#install">Install Kioku</a>
          <a class="btn btn-ghost" href="{make_url(base, '/docs/')}">Read the docs</a>
          <a class="btn btn-ghost" href="{REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
        </div>
      </div>
      <div class="hero-mark" aria-hidden="true">
        <img src="{make_url(base, '/assets/kioku-mark.svg')}" alt="" width="280" height="217">
      </div>
    </section>

    <div class="band-alt">
      <section class="band" aria-labelledby="demo-title">
        <div class="section-head">
          <h2 id="demo-title">A decision, replaced cleanly</h2>
          <p>Active search returns the current decision while marking the old one as superseded. Nothing disappears silently.</p>
        </div>
        <div class="terminal">
          <div class="terminal-bar"><span>kioku supersede &middot; real CLI output</span><span>local sqlite</span></div>
          <pre class="terminal-pre"><span class="t-cmd">$ kioku save --drawer shop --kind decision "Deploys run on Fridays" "The shop deploys every Friday afternoon."</span>
<span class="t-ok">saved #1 | drawer shop | loose | kind decision</span>

<span class="t-cmd">$ kioku supersede 1 --reason "A Friday deploy broke checkout until Monday." \\
    "Deploys run on Tuesdays" "Deploy Tuesday mornings so fixes land the same week."</span>
<span class="t-ok">saved #2 | drawer shop | loose | kind decision | supersedes #1</span>

<span class="t-cmd">$ kioku search deploys</span>
<span class="t-dim">search for "deploys" in every drawer except personal and system</span>
#2 | decision | yours | drawer shop | Deploys run on Tuesdays
&gt; Deploy Tuesday mornings so fixes land the same week.
#1 | decision | yours | drawer shop | <span class="t-sup">superseded</span> | Deploys run on Fridays
  the one that counts today is #2; read it with: kioku show 2
  superseded by #2: Deploys run on Tuesdays

<span class="t-cmd">$ kioku history 2</span>
history of memory #2
#1 -&gt; #2 | claude | A Friday deploy broke checkout until Monday.
valid today: #2</pre>
        </div>
      </section>
    </div>

    <section class="band" id="install" aria-labelledby="install-title">
      <div class="section-head">
        <h2 id="install-title">Install with zero surprises</h2>
        <p>SHA-256 verified binaries, no sudo required, backups created before every config change, and one-command byte-for-byte undo.</p>
      </div>
      <div data-tabs>
        <div class="tabs" role="tablist" aria-label="Install methods">
          <button class="tab-btn" role="tab" id="tab-preview" aria-controls="panel-preview" aria-selected="true" type="button">Preview first (recommended)</button>
          <button class="tab-btn" role="tab" id="tab-unix" aria-controls="panel-unix" aria-selected="false" type="button">Linux / macOS one-liner</button>
          <button class="tab-btn" role="tab" id="tab-win" aria-controls="panel-win" aria-selected="false" type="button">Windows PowerShell</button>
          <button class="tab-btn" role="tab" id="tab-undo" aria-controls="panel-undo" aria-selected="false" type="button">Undo</button>
        </div>
        <div class="tab-panel" role="tabpanel" id="panel-preview" aria-labelledby="tab-preview">
          <div class="code-wrap">
            <button class="copy-btn" type="button" data-copy>Copy</button>
            <pre><code>curl -fsSL {RAW_URL}/install.sh | KIOKU_NO_SETUP=1 sh
kioku setup --list
kioku setup</code></pre>
          </div>
          <ul class="install-notes">
            <li>Puts <code>kioku</code> and <code>kioku-mcp</code> in <code>~/.local/bin</code> without touching any tool settings first.</li>
            <li><code>kioku setup --list</code> prints every file, hook, and MCP entry it would write before anything changes.</li>
            <li>Never edits your <code>CLAUDE.md</code>, <code>GEMINI.md</code>, or <code>AGENTS.md</code>.</li>
          </ul>
        </div>
        <div class="tab-panel" role="tabpanel" id="panel-unix" aria-labelledby="tab-unix" hidden>
          <div class="code-wrap">
            <button class="copy-btn" type="button" data-copy>Copy</button>
            <pre><code>curl -fsSL {RAW_URL}/install.sh | sh</code></pre>
          </div>
          <p class="install-notes">Supports 64-bit Linux (x86_64, aarch64, WSL2) and macOS (Apple Silicon and Intel). See <a href="{make_url(base, '/docs/start/install/')}">Install guide</a> for Homebrew and manual tarballs.</p>
        </div>
        <div class="tab-panel" role="tabpanel" id="panel-win" aria-labelledby="tab-win" hidden>
          <div class="code-wrap">
            <button class="copy-btn" type="button" data-copy>Copy</button>
            <pre><code>powershell -NoProfile -Command "irm {RAW_URL}/install.ps1 | iex"</code></pre>
          </div>
          <p class="install-notes">Installs <code>kioku.exe</code> and <code>kioku-mcp.exe</code> into <code>%USERPROFILE%\\.local\\bin</code> with no administrator rights.</p>
        </div>
        <div class="tab-panel" role="tabpanel" id="panel-undo" aria-labelledby="tab-undo" hidden>
          <div class="code-wrap">
            <button class="copy-btn" type="button" data-copy>Copy</button>
            <pre><code>kioku setup --undo</code></pre>
          </div>
          <p class="install-notes">Removes Kioku from every tool and restores edited configs byte-for-byte while preserving your database and backups.</p>
        </div>
      </div>
    </section>

    <div class="band-alt">
      <section class="band" aria-labelledby="tools-title">
        <div class="section-head">
          <h2 id="tools-title">Native parity across four major agents + 7 MCP tools</h2>
          <p>Memory is not locked to a single vendor. Four coding agents ship with native lifecycle hooks; seven more connect automatically via <code>kioku-mcp</code>.</p>
        </div>
        <div class="table-scroll">
          <table>
            <thead>
              <tr>
                <th>Platform</th>
                <th>Session brief</th>
                <th>Post-compact</th>
                <th>Decision watch</th>
                <th>Turn-end bounce</th>
                <th>Measured on</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td><strong>Claude Code</strong></td>
                <td><code>SessionStart</code></td>
                <td><code>SessionStart</code> (compact)</td>
                <td><code>UserPromptSubmit</code> (+ window alert)</td>
                <td><code>Stop</code></td>
                <td>Linux (live), macOS (CI), Windows (hooks firing)</td>
              </tr>
              <tr>
                <td><strong>Antigravity</strong></td>
                <td><code>SessionStart</code></td>
                <td>--</td>
                <td><code>PreInvocation</code></td>
                <td><code>Stop</code> (subagent-safe)</td>
                <td>Linux (live), macOS (CI), Windows (<code>cmd.exe</code>)</td>
              </tr>
              <tr>
                <td><strong>OpenCode</strong> (v2 &amp; v1.1.50+)</td>
                <td>Plugin (<code>session-start</code>)</td>
                <td>Plugin (<code>session-compact</code>)</td>
                <td>Plugin (<code>reminder</code>)</td>
                <td>Plugin (<code>session-end</code>)</td>
                <td>Linux (live), Windows (live), macOS (CI)</td>
              </tr>
              <tr>
                <td><strong>Codex</strong> (<code>codex-cli</code>)</td>
                <td><code>SessionStart</code></td>
                <td><code>SessionStart</code> (compact)</td>
                <td><code>UserPromptSubmit</code></td>
                <td><code>Stop</code> (<code>decision: block</code>)</td>
                <td>Linux (live <code>SessionStart</code>/prompt), macOS (CI), Windows (MCP)</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p style="margin-top: 1rem; color: var(--ink-soft); font-size: 0.92rem;">
          Also auto-connected via MCP: <strong>Cursor</strong>, <strong>Claude Desktop</strong>, <strong>Gemini CLI</strong>, <strong>VS Code (Copilot)</strong>, <strong>Devin</strong>, <strong>Kiro</strong>, and <strong>Pi</strong>. Full per-platform notes in <a href="{make_url(base, '/docs/reference/hookup/')}">Hookup reference</a>.
        </p>
      </section>
    </div>

    <section class="band" aria-labelledby="why-title">
      <div class="section-head">
        <h2 id="why-title">Built for long-running real work</h2>
      </div>
      <div class="grid-3">
        <article class="card">
          <h3>Drawers with per-agent permissions</h3>
          <p>Tie an agent to a drawer with <code>kioku admin agent add codex --drawer shop</code> and the other drawers do not exist for it. The <code>personal</code> drawer stays closed to every agent until you open it. <a href="{make_url(base, '/docs/guides/personal-drawer/')}">What it does and does not protect</a>.</p>
        </article>
        <article class="card">
          <h3>Append-only supersede trail</h3>
          <p>Decisions evolve. Replace outdated facts with <code>kioku supersede --reason</code> so searches stay clean while full audit history remains one command away.</p>
        </article>
        <article class="card">
          <h3>Deterministic local search</h3>
          <p>Embedded SQLite FTS5 with stemming and project-drawer boost (~15 ms across 8,000 memories). No vector DB, no API keys, no background daemon, zero network calls.</p>
        </article>
        <article class="card">
          <h3>Tasks with real proof</h3>
          <p>Open, take, note, park, and close work across sessions. Commit proofs verify the hash exists in the drawer's git repository; quiet tasks surface automatically.</p>
        </article>
        <article class="card">
          <h3>Entity map</h3>
          <p>Connect machines, services, people, and repos in a local graph, and see what depends on what with <code>kioku thing</code>.</p>
        </article>
        <article class="card">
          <h3>Reversible by design</h3>
          <p>Every config file is backed up before modification. <code>kioku setup --undo</code> is tested byte-for-byte across all 11 supported Unix tools. <code>kioku import</code> previews records from Engram, claude-mem, or the MCP memory server before it writes any.</p>
        </article>
      </div>
    </section>

    <div class="band-alt">
      <section class="band" aria-labelledby="docs-title">
        <div class="section-head">
          <h2 id="docs-title">Documentation</h2>
          <p>Everything from initial setup to every command, hook payload, and MCP tool schema.</p>
        </div>
        <div class="grid-2">
{sec_cards}
        </div>
      </section>
    </div>

    <section class="band" aria-labelledby="changes-title">
      <div class="section-head">
        <h2 id="changes-title">Latest release notes</h2>
      </div>
      <div class="prose">
{latest_html}
        <p><a href="{make_url(base, '/changelog/')}">Read the full changelog</a></p>
      </div>
    </section>"""

    return layout_page(
        title="Kioku -- Local-first memory for AI coding agents",
        description="Local-first memory for AI coding agents. Drawers with per-agent permissions, facts superseded without losing their history, and a one-line install for Claude Code, Antigravity, OpenCode, Codex, and more.",
        body=body,
        base=base,
        active_nav="home",
        version=version,
    )


def write_file(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def build_site(root: Path, out: Path, base: str) -> int:
    version = read_version(root)
    sections = discover_docs(root)
    resolve = build_link_resolver(root, sections, base)

    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True, exist_ok=True)

    shutil.copytree(root / "site" / "assets", out / "assets")
    write_file(out / ".nojekyll", "")
    write_file(out / "robots.txt", "User-agent: *\nAllow: /\n")

    write_file(out / "index.html", build_home(root, sections, version, base, resolve))

    # Flat ordered list of all doc pages for prev/next navigation.
    flat_pages: list[tuple[str, str]] = []
    for sec in sections:
        flat_pages.append((sec.route, sec.title))
        for page in sec.pages:
            flat_pages.append((page.route, page.title))

    def render_doc_shell(src_path: Path, route: str, title: str, summary: str, idx: int | None) -> str:
        rel = src_path.relative_to(root).as_posix()
        raw_md = src_path.read_text(encoding="utf-8")
        content_html, toc = render_markdown(raw_md, lambda t: resolve(rel, t))
        sidebar = build_sidebar(sections, route, base)
        toc_html = build_toc(toc)

        pager_parts: list[str] = []
        if idx is not None:
            if idx > 0:
                pr, pt = flat_pages[idx - 1]
                pager_parts.append(f'<a href="{make_url(base, pr)}"><span>Previous</span>{html.escape(pt)}</a>')
            else:
                pager_parts.append("<span></span>")
            if idx + 1 < len(flat_pages):
                nr, nt = flat_pages[idx + 1]
                pager_parts.append(f'<a href="{make_url(base, nr)}"><span>Next</span>{html.escape(nt)}</a>')
        pager_html = f'<nav class="pager" aria-label="Page navigation">{"".join(pager_parts)}</nav>' if pager_parts else ""

        shell_cls = "docs-shell has-toc" if toc_html else "docs-shell"
        shell = f"""    <div class="{shell_cls}">
      <details class="docs-mobile-nav">
        <summary>Documentation menu</summary>
        <div style="margin-top: 0.9rem;">{sidebar}</div>
      </details>
      <nav class="docs-sidebar-desktop" aria-label="Documentation">
{sidebar}
      </nav>
      <article class="prose">
{content_html}
{pager_html}
      </article>
{toc_html}
    </div>"""
        return layout_page(
            title=f"{title} -- Kioku Docs",
            description=summary or f"Kioku documentation: {title}",
            body=shell,
            base=base,
            active_nav="docs",
            version=version,
        )

    # /docs/ index
    docs_index = root / "docs" / "README.md"
    dt, ds = first_title_and_summary(docs_index)
    write_file(out / "docs" / "index.html", render_doc_shell(docs_index, "/docs/", dt, ds, None))

    # Every section and page
    page_count = 2  # home + /docs/
    flat_idx = 0
    for sec in sections:
        write_file(
            out / "docs" / sec.slug / "index.html",
            render_doc_shell(sec.src, sec.route, sec.title, sec.summary, flat_idx),
        )
        flat_idx += 1
        page_count += 1
        for page in sec.pages:
            write_file(
                out / "docs" / sec.slug / page.slug / "index.html",
                render_doc_shell(page.src, page.route, page.title, page.summary, flat_idx),
            )
            flat_idx += 1
            page_count += 1

    # /changelog/
    cl_html, cl_toc = render_markdown(
        (root / "CHANGELOG.md").read_text(encoding="utf-8"),
        lambda t: resolve("CHANGELOG.md", t),
    )
    cl_toc_html = build_toc(cl_toc)
    cl_cls = "docs-shell has-toc" if cl_toc_html else "docs-shell"
    cl_body = f"""    <div class="{cl_cls}">
      <div></div>
      <article class="prose">
{cl_html}
      </article>
{cl_toc_html}
    </div>"""
    write_file(
        out / "changelog" / "index.html",
        layout_page(
            title="Changelog -- Kioku",
            description="What changed in each version of Kioku.",
            body=cl_body,
            base=base,
            active_nav="changelog",
            version=version,
        ),
    )
    page_count += 1

    # /404.html
    not_found = f"""    <section class="band">
      <div class="prose">
        <h1>Page not found</h1>
        <p>The page you requested does not exist here.</p>
        <p><a href="{make_url(base, '/')}">Return to Kioku home</a> or browse the <a href="{make_url(base, '/docs/')}">documentation</a>.</p>
      </div>
    </section>"""
    write_file(
        out / "404.html",
        layout_page(
            title="Page not found -- Kioku",
            description="Page not found.",
            body=not_found,
            base=base,
            active_nav="",
            version=version,
        ),
    )
    return page_count


def main() -> None:
    parser = argparse.ArgumentParser(description="Build Kioku static documentation site.")
    parser.add_argument("--out", default="site/dist", help="Output directory")
    parser.add_argument("--base-url", default="/kioku", help="URL base path (use '' for root)")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    out = (root / args.out).resolve() if not Path(args.out).is_absolute() else Path(args.out)
    count = build_site(root, out, args.base_url.rstrip("/"))
    print(f"built {count} pages into {out} (base={args.base_url!r})")


if __name__ == "__main__":
    main()
