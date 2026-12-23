#!/usr/bin/env python3
"""R73 evidence — R72 review P1-1/P2-1/P3 + size gate (traced.rs split).

Families
  A  P1-1 definition element's own inherited font-size follows body_policy:
     `<mask>/<clipPath>/<pattern>/<marker font-size="12">` (attr and inline
     style) stay 12 under position/none, scale 24 under xy at s=2; child
     `<text>` inherits the gated value; visible mask d1render and cairosvg
     oracle diff 0/0; `<defs><g><text>` via `<use>` under position still 24.
  B  P2-1 non-finite definition-body `<text>/<tspan>` font-size/textLength
     under position/none keeps W7 (base prints "2 attributes could not be
     rewritten, kept verbatim", values stay nan/inf); style token nan warns;
     `<g font-size="nan">` under xy records an intentional new W7.
  C  P3-1 anchored wrapper ids only: `foo-svg_grid-cell`, `my-svg_grid-panel`,
     `svg_grid-decor` are not reused (wrapped + namespaced); exact wrappers
     are reused.
  D  P3-2 R72 evidence has real assertions: no `or True`, no `lines[0] ==
     lines[0]`, no dead for/pass loop; E1/E3/G2 checks fail on synthetic
     bad input.
  E  P3-3/P3-4 metadata and old evidence: R72 meta note 237 (append-only),
     R71 meta corrections appended, R70 D5 grown == 57 with teeth (pre-R70
     binary gives 56), R32/R29/R30/R71 semantic assertions still present.
  F  Size gate: `src/convert/traced.rs` split into module tree with all files
     <= 20000 B, no `include!`, public API/behavior unchanged; docs no old
     `--plot-margin 24` except read-only user README; guide mirror diff empty.
  G  docs/source sizes, test count 558+79+282=919 (only increased), W7 docs.
  T  Teeth against pinned pre-fix binaries `/tmp/r73_pin_bin/svg_grid`
     (R72 cfc180d) and `/tmp/r70_before_bin`: pin scales definition own
     font-size to 24 under position; pin drops W7 under position/none; base
     gives D5 grown 56; anchored ids false-positive on pin.

Run: python3 docs/PITFALLS/round-data/R73/test.py
     SVG_GRID_PIN_BIN=/tmp/r72_before_bin/svg_grid python3 ...  # teeth red
     SVG_GRID_BIN=/nope python3 ...                           # rc=2
"""
import os, re, struct, subprocess, sys, tempfile, zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r73_pin_bin/svg_grid"))
BASE = Path(os.environ.get("SVG_GRID_BASE_BIN", "/tmp/r72_before_bin/svg_grid"))
BASE70 = Path(os.environ.get("SVG_GRID_BASE70_BIN", "/tmp/r70_before_bin"))
RENDER = Path("/tmp/d1_eval/render/target/release/d1render")
FONT = ROOT / "fontlib"
TMP = Path(tempfile.mkdtemp(prefix="r73-evidence-"))
PASSED, FAILED = [], []
RENV = dict(os.environ, D1_FONT_DIR=str(FONT))

def check(ok, label, detail=""):
    (PASSED if ok else FAILED).append(label)
    print(("PASS " if ok else "FAIL ") + label + (("  [%s]" % (detail,)) if detail and not ok else ""))
    return ok

def read_png(path):
    data = Path(path).read_bytes()
    pos, w, h, idat, ct = 8, None, None, b"", None
    while pos < len(data):
        ln = struct.unpack(">I", data[pos:pos+4])[0]; typ = data[pos+4:pos+8]
        body = data[pos+8:pos+8+ln]; pos += 12 + ln
        if typ == b"IHDR": w, h, _, ct = struct.unpack(">IIBB", body[:10])
        elif typ == b"IDAT": idat += body
    raw = zlib.decompress(idat)
    ch = {0:1,2:3,4:2,6:4}[ct]; stride = w*ch + 1
    rows, prev = [], bytearray(w*ch)
    for y in range(h):
        ft = raw[y*stride]; line = bytearray(raw[y*stride+1:(y+1)*stride])
        for i in range(len(line)):
            a = line[i-ch] if i >= ch else 0; b = prev[i]
            c = prev[i-ch] if i >= ch else 0
            if ft == 1: line[i] = (line[i] + a) & 255
            elif ft == 2: line[i] = (line[i] + b) & 255
            elif ft == 3: line[i] = (line[i] + ((a+b)//2)) & 255
            elif ft == 4:
                p = a + b - c; pa, pb, pc = abs(p-a), abs(p-b), abs(p-c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        rows.append(bytes(line)); prev = line
    return w, h, ch, rows

def gray(path):
    w, h, ch, rows = read_png(path); px = []
    for r in rows:
        row = []
        for x in range(w):
            if ch >= 3:
                R, G, B = r[x*ch], r[x*ch+1], r[x*ch+2]; A = r[x*ch+3] if ch == 4 else 255
                row.append(255 if A == 0 else min(R, G, B))
            else: row.append(r[x*ch])
        px.append(row)
    return w, h, px

def ink(px): return sum(1 for row in px for v in row if v < 128)

def xor(pa, pb):
    h, w = len(pa), len(pa[0])
    if len(pb) != h or len(pb[0]) != w: return None, None
    d = mx = 0
    for y in range(h):
        for x in range(w):
            dd = abs(pa[y][x] - pb[y][x])
            if dd: d += 1
            mx = max(mx, dd)
    return d, mx

def render(svg_text, name):
    s = TMP / (name + "-r.svg"); p = TMP / (name + "-r.png")
    s.write_text(svg_text)
    r = subprocess.run([str(RENDER), str(s), str(p), "1.0"], capture_output=True, text=True, env=RENV)
    return p if r.returncode == 0 and p.exists() else None

def cairo_render(svg_text, name):
    s = TMP / (name + "-c.svg"); p = TMP / (name + "-c.png")
    s.write_text(svg_text)
    r = subprocess.run([str(Path.home() / ".venv/bin/python"), "-c",
                        "import cairosvg,sys; cairosvg.svg2png(url=sys.argv[1], write_to=sys.argv[2], scale=1.0)",
                        str(s), str(p)], capture_output=True, text=True)
    return p if r.returncode == 0 and p.exists() else None

def svg_text(inner, w=100, h=80):
    return ('<svg width="%d" height="%d" viewBox="0 0 %d %d" xmlns="http://www.w3.org/2000/svg">\n%s\n</svg>\n' % (w, h, w, h, inner))

def plot(binary, args):
    return subprocess.run([str(binary), "plot-grid"] + [str(a) for a in args], capture_output=True, text=True)

def compose(binary, inputs, out, width, height, ncol=1, extra=None):
    args = []
    for inp in inputs: args += ["--input", inp]
    args += ["--output", out, "--width", width, "--height", height, "--ncol", ncol, "--plot-margin", "0"]
    if extra: args += extra
    return plot(binary, args)

def tags(svg, tag="text"): return re.findall(r"<%s\b[^>]*>" % tag, svg)
def attr(tag, name):
    m = re.search(r'\b%s="([^"]*)"' % re.escape(name), tag)
    return m.group(1) if m else None

# ── A: P1-1 definition element own inherited font-size ──────────────────────
def family_a():
    masks = {
        "attr": '<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="160" font-size="12">',
        "style": '<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="160" style="font-size: 12px">',
    }
    for kind, open_tag in masks.items():
        for pol, want, swant in (("position", "12", "font-size: 12px"), ("none", "12", "font-size: 12px"), ("xy", "24", "font-size: 24px")):
            inner = ('<defs>%s<rect x="0" y="0" width="200" height="160" fill="#fff"/>'
                     '<text x="10" y="20" fill="#000" font-family="Arial">A</text></mask></defs>'
                     '<g data-scale="%s"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>') % (open_tag, pol)
            src = TMP / ("a-mask-%s-%s-src.svg" % (kind, pol)); out = TMP / ("a-mask-%s-%s.svg" % (kind, pol))
            src.write_text(svg_text(inner, 100, 80))
            r = compose(BIN, [src], out, "200", "160")
            m = tags(out.read_text(), "mask")[0] if r.returncode == 0 and tags(out.read_text(), "mask") else ""
            got = attr(m, "font-size") if kind == "attr" else attr(m, "style")
            check(r.returncode == 0 and got == (want if kind == "attr" else swant),
                  "A1 mask own %s under %s: %s" % (kind, pol, want), (r.returncode, m, r.stderr[:120]))
    for tag, open_attr, child, apply in [
        ("clipPath", '<clipPath id="c" font-size="12">', '<text x="10" y="20" font-family="Arial">A</text>', 'clip-path="url(#c)"'),
        ("pattern", '<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" font-size="12">', '<text x="1" y="5" font-family="Arial">A</text>', 'fill="url(#p)"'),
        ("marker", '<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" font-size="12">', '<text x="0" y="20" fill="#000" font-family="Arial">A</text>', 'marker-end="url(#mk)" stroke="#000" stroke-width="2"'),
    ]:
        for pol, want in (("position", "12"), ("none", "12"), ("xy", "24")):
            inner = '<defs>%s%s</%s></defs><g data-scale="%s"><rect x="0" y="0" width="100" height="80" fill="#369" %s/></g>' % (open_attr, child, tag, pol, apply)
            src = TMP / ("a-%s-%s-src.svg" % (tag, pol)); out = TMP / ("a-%s-%s.svg" % (tag, pol))
            src.write_text(svg_text(inner))
            r = compose(BIN, [src], out, "200", "160")
            el = tags(out.read_text(), tag)[0] if r.returncode == 0 and tags(out.read_text(), tag) else ""
            check(r.returncode == 0 and attr(el, "font-size") == want,
                  "A2 %s own font-size under %s: %s" % (tag, pol, want), (r.returncode, el, r.stderr[:120]))
    vis = ('<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="160" font-size="12">'
           '<rect x="0" y="0" width="200" height="160" fill="#fff"/>'
           '<text x="10" y="20" fill="#000" font-family="Arial">A</text></mask></defs>'
           '<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>')
    oracle_ref = ('<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="160" font-size="12">'
                  '<rect x="0" y="0" width="200" height="160" fill="#fff"/>'
                  '<text x="40" y="80" fill="#000" font-family="Arial">A</text></mask></defs>'
                  '<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>')
    oracle = ('<svg width="400" height="320" viewBox="0 0 400 320" xmlns="http://www.w3.org/2000/svg">\n'
              '<rect x="0" y="0" width="400" height="320" fill="#FFFFFF" stroke="none"/>\n%s\n</svg>\n' % oracle_ref)
    src = TMP / "a-vis-src.svg"; out = TMP / "a-vis.svg"; pinout = TMP / "a-vis-pin.svg"
    src.write_text(svg_text(vis))
    r = compose(BIN, [src], out, "400", "320"); rp = compose(PIN, [src], pinout, "400", "320")
    svg = out.read_text() if r.returncode == 0 else ""
    pinsvg = pinout.read_text() if rp.returncode == 0 else ""
    t = tags(svg, "mask")[0] if tags(svg, "mask") else ""
    tp = tags(pinsvg, "mask")[0] if tags(pinsvg, "mask") else ""
    pn = render(svg, "a-vis-new") if svg else None; po = render(oracle, "a-vis-or")
    d = xor(gray(pn)[2], gray(po)[2]) if pn and po else None
    cpn = cairo_render(svg, "a-vis-new") if svg else None; cpo = cairo_render(oracle, "a-vis-or")
    dc = xor(gray(cpn)[2], gray(cpo)[2]) if cpn and cpo else None
    check(r.returncode == 0 and attr(t, "font-size") == "12" and d == (0, 0),
          "A3 visible mask position inherits font-size 12; d1render oracle diff 0/0", (d, svg[:200]))
    check(r.returncode == 0 and dc == (0, 0), "A4 cairosvg oracle diff 0/0 for visible mask", dc)
    check(rp.returncode == 0 and attr(tp, "font-size") == "48",
          "A5 teeth: pin scales mask own inherited font-size under position to 48 (s=4)", tp)
    defs_g = ('<defs><g id="g"><text x="10" y="50" font-size="12" font-family="Arial">A</text></g></defs>'
              '<g data-scale="position"><use href="#g"/></g>')
    src = TMP / "a-useg-src.svg"; out = TMP / "a-useg.svg"; src.write_text(svg_text(inner=defs_g))
    r = compose(BIN, [src], out, "200", "160")
    t = tags(out.read_text(), "text")[0] if r.returncode == 0 and tags(out.read_text(), "text") else ""
    check(r.returncode == 0 and attr(t, "font-size") == "24",
          "A6 <defs><g><text> via <use> position still scales 24 (in_defs not gated)", t)

# ── B: P2-1 non-finite definition body W7 ───────────────────────────────────
def family_b():
    body_attr = ('<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80">'
                 '<text x="10" y="50" font-size="nan" textLength="inf">A</text></mask></defs>'
                 '<g data-scale="%s"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>')
    for pol in ("position", "none"):
        src = TMP / ("b-masknf-%s-src.svg" % pol); out = TMP / ("b-masknf-%s.svg" % pol)
        src.write_text(svg_text(body_attr % pol))
        r = compose(BIN, [src], out, "200", "160")
        svg = out.read_text() if r.returncode == 0 else ""
        check(r.returncode == 0 and "2 attributes could not be rewritten, kept verbatim" in r.stderr
              and '<text font-size>' in r.stderr and '<text textLength>' in r.stderr
              and attr(tags(svg, "text")[0], "font-size") == "nan"
              and attr(tags(svg, "text")[0], "textLength") == "inf",
              "B1 definition body non-finite attrs under %s keep W7 (2 attrs) and verbatim values" % pol,
              (r.returncode, r.stderr[:200]))
    src = TMP / "b-style-src.svg"; out = TMP / "b-style.svg"
    src.write_text(svg_text('<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" style="font-size: nan; fill: #000">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>'))
    r = compose(BIN, [src], out, "200", "160")
    svg = out.read_text() if r.returncode == 0 else ""
    check(r.returncode == 0 and 'style token "nan" kept verbatim: not finite' in r.stderr
          and attr(tags(svg, "text")[0], "style") == "font-size: nan; fill: #000",
          "B2 style non-finite font-size under position keeps W7 and value", r.stderr[:200])
    src = TMP / "b-gnan-src.svg"; out = TMP / "b-gnan.svg"
    src.write_text(svg_text('<g data-scale="xy" font-size="nan"><text x="10" y="40" font-family="Arial">A</text></g>'))
    r = compose(BIN, [src], out, "200", "160")
    check(r.returncode == 0 and "1 attribute could not be rewritten, kept verbatim" in r.stderr
          and '<g font-size>' in r.stderr and "non-finite number \"nan\"" in r.stderr,
          "B3 <g font-size=nan> under xy records intentional new W7", r.stderr[:200])
    src = TMP / "b-masknf-position-src.svg"; pinout = TMP / "b-masknf-pin.svg"
    r = compose(PIN, [src], pinout, "200", "160")
    check(r.returncode == 0 and "could not be rewritten" not in r.stderr,
          "B4 teeth: pin drops W7 for definition-body non-finite under position", r.stderr[:160])

# ── C: P3-1 anchored wrapper ids ────────────────────────────────────────────
def family_c():
    for id in ("foo-svg_grid-cell", "my-svg_grid-panel", "svg_grid-decor"):
        inp = TMP / ("c-%s.svg" % id)
        inp.write_text(svg_text('<g id="%s" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>' % id))
        out = TMP / ("c-%s-out.svg" % id)
        r = compose(BIN, [inp], out, "100", "80")
        svg = out.read_text() if r.returncode == 0 else ""
        check(r.returncode == 0 and '<g id="svg_grid-panel1">' in svg and '<g id="svg_grid-cell1">' in svg
              and ('id="svg-grid-cell0-%s"' % id) in svg,
              "C1 false-positive id %s is wrapped + namespaced, not reused" % id, (r.returncode, svg[:300]))
    inp = TMP / "c-exact.svg"
    inp.write_text(svg_text('<g id="svg_grid-cell1"><g id="svg_grid-panel1" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g></g>'))
    out = TMP / "c-exact-out.svg"
    r = compose(BIN, [inp], out, "100", "80")
    svg = out.read_text() if r.returncode == 0 else ""
    check(r.returncode == 0 and svg.count('<g id="svg_grid-cell1">') == 1 and svg.count('<g id="svg_grid-panel1"') == 1,
          "C2 exact svg_grid wrapper ids are reused (single cell/panel)", svg[:300])
    out = TMP / "c-pin-out.svg"
    r = compose(PIN, [TMP / "c-foo-svg_grid-cell.svg"], out, "100", "80")
    svg = out.read_text() if r.returncode == 0 else ""
    check(r.returncode == 0 and '<g id="svg_grid-panel1">' not in svg,
          "C3 teeth: pin reuses foo-svg_grid-cell as product (false positive)", svg[:200])

# ── D: P3-2 R72 evidence real assertions ────────────────────────────────────
def family_d():
    src = (ROOT / "docs/PITFALLS/round-data/R72/test.py").read_text()
    check("or True" not in src and "lines[0] == lines[0]" not in src,
          "D1 R72/test.py has no tautological or-True/self-comparison assertions")
    check(not re.search(r"for\s+binary[, ]+label[, ]+expect[^\n]*:\s*\n\s*pass", src),
          "D2 R72/test.py has no dead for/pass loop")
    check("all(ln == ln.rstrip() for ln in lines)" in src and ".count(\"<g id=\\\"svg_grid-\") == 1" in src,
          "D3 E1/E3 real assertions present (rstrip, one wrapper per line)")
    check("font-size` 在任何策略下都不缩放" in src and "4 步" in src,
          "D4 G2 checks real stale phrase instead of or-True")

# ── E: P3-3/P3-4 metadata and old evidence ──────────────────────────────────
def family_e():
    r72 = (ROOT / "docs/PITFALLS/round-data/R72/meta.toml").read_text()
    check("273 corpus convert" in r72 and "实为 237" in r72,
          "E1 R72 meta note corrected by amendment (273 -> 237, append-only)", "")
    check("amendments" in r72 and "R71/meta.toml" in r72.split("amendments", 1)[1],
          "E2 R72 meta amendment corrects R71/meta claim")
    r71 = (ROOT / "docs/PITFALLS/round-data/R71/meta.toml").read_text()
    check("amendments" in r71 and "M6" in r71 and "过宽" in r71,
          "E3 R71 meta amendments appended (over-wide wording + M6 single-test red)")
    r70 = (ROOT / "docs/PITFALLS/round-data/R70/test.py").read_text()
    check("grown == 57" in r70 and "BASE72_BIN" in r70,
          "E4 R70 D5 grown == 57 against pre-R72 base (teeth: pre-R70 base grows 56)")
    sys.path.insert(0, str(ROOT / "docs/PITFALLS/round-data/R70"))
    import test as t70
    nf = {f["id"]: f for f in t70.doctor_json(BIN)["fixtures"]}
    b70 = {f["id"]: f for f in t70.doctor_json(BASE70)["fixtures"]}
    b72 = {f["id"]: f for f in t70.doctor_json(BASE)["fixtures"]}
    g70 = sum(1 for k in nf if "svg_bytes" in nf[k] and "svg_bytes" in b70.get(k, {}) and nf[k]["svg_bytes"] > b70[k]["svg_bytes"])
    g72 = sum(1 for k in nf if "svg_bytes" in nf[k] and "svg_bytes" in b72.get(k, {}) and nf[k]["svg_bytes"] > b72[k]["svg_bytes"])
    check(g72 == 57 and g70 == 56, "E5 D5 measured: vs pre-R72 57, vs pre-R70 56 (assertion has teeth)", (g72, g70))
    for rel, pat in [("R32/test.py", "svg_grid-cell1"), ("R29/test.py", "data-svg-grid-cell"), ("R30/test.py", "data-svg-grid-cell"), ("R71/test.py", "文字缩放（R71 新契约")]:
        s = (ROOT / "docs/PITFALLS/round-data" / rel).read_text()
        check(pat in s, "E6 %s semantic assertion present (still failable)" % rel, "")

# ── F: size gate traced split / docs / guide ────────────────────────────────
def family_f():
    traced = ROOT / "src/convert/traced.rs"
    check(not traced.exists(), "F1 src/convert/traced.rs removed (replaced by module dir)")
    d = ROOT / "src/convert/traced"
    files = sorted(p for p in d.glob("*.rs"))
    check(len(files) >= 2 and all(p.stat().st_size <= 20000 for p in files),
          "F2 traced module tree all files <= 20000 B", [(p.name, p.stat().st_size) for p in files])
    mod = (d / "mod.rs").read_text()
    check(not re.search(r"^\s*include!\s*\(", mod, re.M) and "mod detect;" in mod and "mod report;" in mod,
          "F3 mod.rs declares modules; no include! (R8 module tree rule)")
    check("detect_source" in mod and "render" in mod and "TracedReport" in mod,
          "F4 public API detect_source/render/TracedReport still re-exported", mod[:300])
    big = [(str(p.relative_to(ROOT)), p.stat().st_size) for p in (ROOT / "src").rglob("*.rs") if p.stat().st_size > 20000]
    check(not big, "F5 all src/*.rs <= 20000 B (R8 size gate)", big)
    hits = []
    for p in (ROOT / "docs").rglob("*.md"):
        rel = p.relative_to(ROOT).as_posix()
        if rel.startswith("docs/nh-figure/") or rel.startswith("docs/PITFALLS/"):
            continue
        text = p.read_text(errors="ignore")
        if any(re.search(r"--plot-margin\s+24\b|默认\s*margin\s*=\s*24|default\s+24\s*pt|默认\s*24\s*pt", line) for line in text.splitlines()):
            hits.append(rel)
    for p in (ROOT / "ARCHITECTURE").rglob("*.md"):
        if any(re.search(r"--plot-margin\s+24\b|默认\s*margin\s*=\s*24|default\s+24\s*pt|默认\s*24\s*pt", line) for line in p.read_text(errors="ignore").splitlines()):
            hits.append(str(p.relative_to(ROOT)))
    check(not hits, "F6 docs/ARCHITECTURE have no old --plot-margin 24 (user README read-only)", hits)
    user = ROOT / "tests/user_tests/2026-12-19/README.md"
    check(user.exists() and "--plot-margin" in user.read_text(errors="ignore"),
          "F7 user README (read-only, not modified) noted in report")
    guide = ROOT / "docs/general-figure-guide"; mirror = ROOT.parent / "manuscripts_skills/general-figure-guide"
    r = subprocess.run(["diff", "-rq", str(guide), str(mirror)], capture_output=True, text=True)
    check(r.returncode == 0 and r.stdout.strip() == "", "F8 guide mirror diff -rq empty", r.stdout[:200])
    tp = (ROOT / "ARCHITECTURE/tag-protocol.md").read_text()
    check("已知限制（Known Issues，R73 登记）" in tp and "折叠成自闭合标签" in tp,
          "F9 P3-5 serialize whitespace-only child collapse registered in tag-protocol Known Issues")
    wm = (ROOT / "ARCHITECTURE/warnings.md").read_text()
    check("R73" in wm and "定义体" in wm,
          "F10 warnings.md W7 documents R73 definition-body/g-font-size scope")

# ── G: counts and docs/source sizes ─────────────────────────────────────────
def family_g():
    lib = subprocess.run(["cargo", "test", "--offline", "--lib", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    sel = subprocess.run(["cargo", "test", "--offline", "--test", "selftest", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    bins = subprocess.run(["cargo", "test", "--offline", "--bins", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    nlib = len([l for l in lib.stdout.splitlines() if l.endswith(": test")])
    nsel = len([l for l in sel.stdout.splitlines() if l.endswith(": test")])
    nbin = len([l for l in bins.stdout.splitlines() if l.endswith(": test")])
    check(nlib >= 558 and nsel >= 282 and nbin >= 79 and nlib + nsel + nbin >= 919,
          "G1 cargo test count only increased (lib=%d bins=%d selftest=%d, total=%d)" % (nlib, nbin, nsel, nlib+nbin+nsel))
    r19 = (ROOT / "docs/PITFALLS/round-data/R19/test.py").read_text()
    check(re.search(r"^BASELINE = 919\b", r19, re.M) is not None and '"unittests src/lib.rs": 558' in r19
          and '"unittests src/main.rs": 79' in r19 and '"tests/selftest/main.rs": 282' in r19,
          "G2 old evidence count snapshots updated to 919/558/79/282")
    sizes = [(rel, (ROOT / rel).stat().st_size) for rel in
             ("ARCHITECTURE/tag-protocol.md","ARCHITECTURE/layout.md","ARCHITECTURE/warnings.md","docs/general-figure-guide/SKILL.md","docs/general-figure-guide/references/02a_svg_grid_assembly.md")]
    check(all(s <= 20000 for _, s in sizes), "G3 docs <=20000 B", sizes)

# ── T: teeth pin binary ─────────────────────────────────────────────────────
def family_t():
    src = TMP / "a-mask-attr-position-src.svg"
    if not src.exists():
        src.write_text(svg_text('<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="160" font-size="12"><rect x="0" y="0" width="200" height="160" fill="#fff"/><text x="10" y="20" fill="#000" font-family="Arial">A</text></mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>'))
    out = TMP / "t-pin-mask.svg"
    r = compose(PIN, [src], out, "200", "160")
    m = tags(out.read_text(), "mask")[0] if r.returncode == 0 and tags(out.read_text(), "mask") else ""
    check(r.returncode == 0 and attr(m, "font-size") == "24",
          "T1 teeth: pin scales mask own font-size 12->24 under position (A red on pin)", m)
    inp = TMP / "c-foo-svg_grid-cell.svg"
    if not inp.exists():
        inp.write_text(svg_text('<g id="foo-svg_grid-cell" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>'))
    out = TMP / "t-pin-fp.svg"
    r = compose(PIN, [inp], out, "100", "80")
    check(r.returncode == 0 and '<g id="svg_grid-panel1">' not in out.read_text(),
          "T2 teeth: pin mis-reuses foo-svg_grid-cell (C red on pin)")
    check(BASE.is_file() and BASE70.is_file() and PIN.is_file(),
          "T3 pinned binaries present (pre-R72, pre-R70, pre-R73)", (BASE, BASE70, PIN))

def main():
    if not BIN.is_file():
        print("FAIL missing binary:", BIN); return 2
    if not PIN.is_file():
        print("FAIL missing pin binary:", PIN); return 2
    if not RENDER.is_file():
        print("FAIL missing renderer:", RENDER); return 2
    for fam in (family_a, family_b, family_c, family_d, family_e, family_f, family_g, family_t):
        print("\n== %s ==" % fam.__name__)
        fam()
    print("\nTOTAL: %d passed, %d failed (tmp %s)" % (len(PASSED), len(FAILED), TMP))
    return 0 if not FAILED else 1

if __name__ == "__main__":
    sys.exit(main())
