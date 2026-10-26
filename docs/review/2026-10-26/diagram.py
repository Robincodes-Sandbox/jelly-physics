#!/usr/bin/env python3
"""The review's architecture diagram, from data: the workspace graph (cargo metadata), the layer ranks
(crates/harness/tests/layers.rs), lines per crate, and findings.json beside this file. Writes architecture.mmd and
architecture.svg here and the Mermaid block into the report between its diagram markers.

    python3 docs/review/2026-10-26/diagram.py        (from the repo root; needs cargo on PATH)
"""
import json
import pathlib
import re
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REPORT = HERE.parent / "2026-10-26-architecture.md"
SEV = {"high": "#c2410c", "mid": "#b7791f", "low": "#85827a"}


def ranks():
    src = (ROOT / "crates/harness/tests/layers.rs").read_text()
    return {n: int(r) for n, r in re.findall(r'\("(jp-[a-z]+)",\s*(\d+)\)', src)}


def lines(path):
    total = 0
    for f in path.rglob("*"):
        if f.suffix in (".rs", ".wgsl") and f.is_file():
            total += sum(1 for _ in f.open(errors="ignore"))
    return total


def graph():
    meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT,
                                     capture_output=True, text=True, check=True).stdout)
    nodes, edges = {}, []
    for p in meta["packages"]:
        d = pathlib.Path(p["manifest_path"]).parent
        nodes[p["name"]] = {"label": p["name"], "lines": lines(d / "src") + lines(d / "tests") + lines(d / "examples")}
        edges += [(p["name"], x["name"]) for x in p["dependencies"] if x["name"].startswith("jp-")]
    return nodes, sorted(set(edges))


def build():
    data = json.loads((HERE / "findings.json").read_text())
    nodes, edges = graph()
    r = ranks()
    for k, v in nodes.items():
        v["rank"] = r.get(k, -1)
    nodes.update(data["pages"])
    edges += [tuple(e) for e in data["page_edges"]]
    marks = {}
    for f in data["findings"]:
        for at in f["at"]:
            marks.setdefault(at, []).append(f)
    return data, nodes, edges, marks


def mermaid(data, nodes, edges, marks):
    bad = {tuple(e) for e in data["bad_edges"]}
    key = lambda n: n.replace(":", "_").replace("-", "_")
    out = ["flowchart BT"]
    for rank in sorted({v["rank"] for v in nodes.values()}):
        out.append(f"  subgraph L{rank}[rank {rank}]")
        for n, v in nodes.items():
            if v["rank"] == rank:
                fs = marks.get(n, [])
                tag = (" ! " + ",".join(str(f["n"]) for f in fs)) if fs else ""
                out.append(f'    {key(n)}["{v["label"]}<br/>{v["lines"]} lines{tag}"]')
        out.append("  end")
    links = []
    for a, b in edges:
        out.append(f"  {key(a)} --> {key(b)}")
        links.append((a, b) in bad)
    for a, b, why in data["hidden"]:
        out.append(f"  {key(a)} -.-|co-change| {key(b)}")
        links.append(False)
    for i, is_bad in enumerate(links):
        if is_bad:
            out.append(f"  linkStyle {i} stroke:#c2410c,stroke-width:3px")
    for n in nodes:
        fs = marks.get(n, [])
        if fs:
            worst = min(fs, key=lambda f: list(SEV).index(f["sev"]))["sev"]
            out.append(f"  style {key(n)} stroke:{SEV[worst]},stroke-width:3px")
    return "\n".join(out)


def svg(data, nodes, edges, marks):
    bad = {tuple(e) for e in data["bad_edges"]}
    order = sorted({v["rank"] for v in nodes.values()}, reverse=True)
    row_h, pad, width = 110, 30, 1200
    pos = {}
    for i, rank in enumerate(order):
        row = [n for n in nodes if nodes[n]["rank"] == rank]
        ws = [max(16 + 7.3 * len(nodes[n]["label"]), min(260, 5 * nodes[n]["lines"] ** 0.5)) for n in row]
        gap = (width - sum(ws)) / (len(row) + 1)
        x = gap
        for n, w in zip(row, ws):
            pos[n] = (x, pad + i * row_h, w, 52)
            x += w + gap
    h = pad * 2 + len(order) * row_h
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{h + 120}" font-family="ui-monospace,Menlo,monospace" font-size="12">',
         f'<rect width="100%" height="100%" fill="#f3f1ea"/>',
         '<defs><marker id="a" viewBox="0 0 8 8" refX="8" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8z" fill="#85827a"/></marker>',
         '<marker id="r" viewBox="0 0 8 8" refX="8" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L8 4L0 8z" fill="#c2410c"/></marker></defs>']
    centre = lambda n, top: (pos[n][0] + pos[n][2] / 2, pos[n][1] + (0 if top else pos[n][3]))
    for a, b in edges:
        (x1, y1), (x2, y2) = centre(a, False), centre(b, True)
        if pos[a][1] > pos[b][1]:
            (x1, y1), (x2, y2) = centre(a, True), centre(b, False)
        red = (a, b) in bad
        o.append(f'<line x1="{x1:.0f}" y1="{y1:.0f}" x2="{x2:.0f}" y2="{y2:.0f}" stroke="{"#c2410c" if red else "#d6d2c6"}" '
                 f'stroke-width="{3 if red else 1.2}" marker-end="url(#{"r" if red else "a"})"/>')
    for a, b, _ in data["hidden"]:
        (x1, y1), (x2, y2) = centre(a, False), centre(b, True)
        o.append(f'<line x1="{x1 + 12:.0f}" y1="{y1:.0f}" x2="{x2 + 12:.0f}" y2="{y2:.0f}" stroke="#1b1b1a" stroke-dasharray="5 4" stroke-width="1.2"/>')
    for i, rank in enumerate(order):
        o.append(f'<text x="6" y="{pad + i * row_h + 30}" fill="#85827a">{rank}</text>')
    for n, (x, y, w, hh) in pos.items():
        fs = marks.get(n, [])
        worst = min(fs, key=lambda f: list(SEV).index(f["sev"]))["sev"] if fs else None
        o.append(f'<rect x="{x:.0f}" y="{y}" width="{w:.0f}" height="{hh}" fill="#fff" stroke="{SEV[worst] if worst else "#1b1b1a"}" stroke-width="{3 if worst else 1}"/>')
        o.append(f'<text x="{x + 8:.0f}" y="{y + 20}" fill="#1b1b1a">{nodes[n]["label"]}</text>')
        o.append(f'<text x="{x + 8:.0f}" y="{y + 38}" fill="#85827a">{nodes[n]["lines"]} lines</text>')
        for k, f in enumerate(fs):
            cx, cy = x + w - 10 - k * 20, y - 2
            o.append(f'<circle cx="{cx:.0f}" cy="{cy}" r="9" fill="{SEV[f["sev"]]}"/>')
            o.append(f'<text x="{cx:.0f}" y="{cy + 4}" fill="#fff" font-size="10" text-anchor="middle">{f["n"]}</text>')
    y = h + 10
    o.append(f'<text x="{pad}" y="{y}" fill="#1b1b1a">Jelly Physics v4 at {data["commit"]}, {data["date"]}. Rows are layer ranks (layers.rs), pages on top.</text>')
    o.append(f'<text x="{pad}" y="{y + 20}" fill="#c2410c">thick red: a shell on the tools crate.</text>')
    o.append(f'<text x="{pad + 300}" y="{y + 20}" fill="#1b1b1a">dashed: co-change with no typed contract.</text>')
    o.append(f'<text x="{pad}" y="{y + 40}" fill="#85827a">dots: finding numbers in the report, coloured high / mid / low.</text>')
    o.append("</svg>")
    return "\n".join(o)


def main():
    data, nodes, edges, marks = build()
    m = mermaid(data, nodes, edges, marks)
    (HERE / "architecture.mmd").write_text(m + "\n")
    (HERE / "architecture.svg").write_text(svg(data, nodes, edges, marks) + "\n")
    if REPORT.exists():
        text = REPORT.read_text()
        block = f"<!-- diagram:start -->\n```mermaid\n{m}\n```\n<!-- diagram:end -->"
        text = re.sub(r"<!-- diagram:start -->.*?<!-- diagram:end -->", lambda _: block, text, flags=re.S)
        REPORT.write_text(text)
    print(f"{len(nodes)} nodes, {len(edges)} edges, {len(data['findings'])} findings")


if __name__ == "__main__":
    main()
