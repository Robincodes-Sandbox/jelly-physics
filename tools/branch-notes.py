#!/usr/bin/env python3
"""A branch's notes from docs/branches.md, for the bottom of its viewer page.

branch-notes.py <branch> <dir>   writes <dir>/viewer/notes.html and, where <dir>/index.html has no place for it
                                 (a branch from before the notes), adds the loader before the viewer's script.
branch-notes.py <branch> --line  prints the section's first line as HTML, for the /b/ index.

docs/branches.md has a `## <branch>` section per branch: a one-line summary, then markdown with `###` headings,
`- ` bullets (two-space continuation lines) and paragraphs. A branch with no section gets a line saying so.
"""
import html
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOADER = (
    '<section id="branch-notes"></section>\n'
    "<script>fetch('viewer/notes.html',{cache:'no-store'}).then((r)=>r.ok?r.text():'')"
    ".then((t)=>{document.getElementById('branch-notes').innerHTML=t}).catch(()=>{})</script>\n"
)
STYLE = (
    '<style>#branch-notes{max-width:880px;margin:28px 0 12px;padding-top:10px;border-top:1px solid #2a2c31}'
    '#branch-notes h2{font-size:12px;font-weight:600;color:#e6e7ea;margin:0 0 6px}'
    '#branch-notes h3{font-size:12px;font-weight:600;color:#c9cbd0;margin:12px 0 4px}'
    '#branch-notes p{margin:0 0 6px}#branch-notes ul{margin:0 0 6px;padding-left:18px}#branch-notes li{margin:2px 0}'
    '#branch-notes code{color:#e6e7ea}#branch-notes .dim{color:#6c6f77}body.phone #branch-notes{display:none}</style>'
)


def section(branch):
    text = (ROOT / "docs" / "branches.md").read_text()
    m = re.search(rf"^## {re.escape(branch)}\s*\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    return m.group(1).strip() if m else ""


def inline(s):
    s = html.escape(s, quote=False)
    s = re.sub(r"`([^`]+)`", r"<code>\1</code>", s)
    s = re.sub(r"\*\*([^*]+)\*\*", r"<b>\1</b>", s)
    return re.sub(r"(https?://[^\s<),]+)", r'<a href="\1">\1</a>', s)


def render(body):
    out, items, para = [], [], []

    def flush():
        if para:
            out.append("<p>" + inline(" ".join(para)) + "</p>")
            para.clear()
        if items:
            out.append("<ul>" + "".join("<li>" + inline(i) + "</li>" for i in items) + "</ul>")
            items.clear()

    for line in body.splitlines():
        if line.startswith("### "):
            flush()
            out.append("<h3>" + inline(line[4:]) + "</h3>")
        elif line.startswith("- "):
            if para:
                flush()
            items.append(line[2:].strip())
        elif line.startswith("  ") and items:
            items[-1] += " " + line.strip()
        elif not line.strip():
            flush()
        else:
            if items:
                flush()
            para.append(line.strip())
    flush()
    return "\n".join(out)


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: branch-notes.py <branch> <dir> | <branch> --line")
    branch, where = sys.argv[1], sys.argv[2]
    body = section(branch)
    if where == "--line":
        print(inline(body.splitlines()[0]) if body else "no notes")
        return
    d = pathlib.Path(where)
    note = render(body) if body else '<p class="dim">No notes for this branch in docs/branches.md.</p>'
    (d / "viewer" / "notes.html").write_text(f"{STYLE}<h2>branch {html.escape(branch)}</h2>\n{note}\n")
    page = d / "index.html"
    text = page.read_text()
    if 'id="branch-notes"' not in text:
        anchor = '<script type="module" src="viewer/viewer.js"></script>'
        text = text.replace(anchor, LOADER + anchor) if anchor in text else text + LOADER
        page.write_text(text)


main()
