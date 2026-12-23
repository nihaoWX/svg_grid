#!/usr/bin/env python3
"""R74 evidence — R73 review P2-1/P2-2/P3 close-out.

Families
  A  P2-1 definition tags: every `defs::DEFINITION_TAGS` tag (mask, clipPath,
     pattern, marker, filter, linearGradient, radialGradient) + `<symbol>` own
     `font-size` (attr and inline style) follows the definition body gate:
     `position`/`none` host keeps 12; under `xy` a verbatim body (viewBox
     pattern/marker/symbol, objectBoundingBox mask/clipPath/gradient,
     markerUnits="strokeWidth") keeps 12 while a user-space body scales to 24.
     d1render oracles for `<filter>`, `<symbol viewBox>` and viewBox `<pattern>`
     render identically to the 12 (oracle 12 vs 24 measured).
  B  P2-2 W7 wording: `ARCHITECTURE/warnings.md` states non-text inherited
     `font-size="nan"` warns under any policy incl position/none and both attr
     and inline style paths; `<g font-size="nan">` and `<g style="font-size:
     nan">` warn under xy/x/y/position/none (rc 0, value kept, bytes stable).
  C  P3 leading zeros: `svg_grid-panel01`/`svg_grid-panel0`/`svg_grid-cell00`
     are not wrapper ids (wrapped + namespaced), `X-svg_grid-panel2` and
     `X-svg_grid-labels3` namespaced forms stay products; R73/test.py has no
     stale four-tag `is_def` assertion; R73/meta.toml amendments record +9 lib
     and the non-existent "+12 注释"; R70b/test.py snapshot consistent (906,
     `R73 加 9 条`, `R74 加 6 条`).
  D  counts/docs/sizes: cargo test only increased (>=919 = 558 lib + 79 bins +
     282 selftest); R19 snapshot 919/558/79/282; src and docs <=20000 B;
     guide mirror diff empty; no tautological assertions in R74 evidence.
  T  teeth against pinned pre-R74 binary `/tmp/r73_pin_bin/svg_grid` (R73
     132fe67): pin scales `<filter>`/`<symbol viewBox>` own font-size 12->24
     under position/xy and viewBox pattern under xy to 24; pin mis-reuses
     `svg_grid-panel01` as a product (leading zero).
"""
import os, re, struct, subprocess, sys, tempfile, zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r73_pin_bin/svg_grid"))
RENDER = Path("/tmp/d1_eval/render/target/release/d1render")
FONT = ROOT / "fontlib"
TMP = Path(tempfile.mkdtemp(prefix="r74-evidence-"))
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

def svg_text(inner, w=100, h=80):
    return ('<svg width="%d" height="%d" viewBox="0 0 %d %d" '
            'xmlns="http://www.w3.org/2000/svg">\n'
            '<rect x="0" y="0" width="%d" height="%d" fill="#FFFFFF" stroke="none"/>\n%s\n</svg>\n'
            % (w, h, w, h, w, h, inner))

def plot(binary, args):
    return subprocess.run([str(binary), "plot-grid"] + [str(a) for a in args],
                          capture_output=True, text=True)

def compose(binary, src_text, name, width="200", height="160"):
    src = TMP / (name + "-src.svg"); out = TMP / (name + ".svg")
    src.write_text(src_text)
    r = plot(binary, ["--input", src, "--output", out, "--width", width,
                      "--height", height, "--ncol", "1", "--plot-margin", "0"])
    return r, out

def tags(svg, tag="text"): return re.findall(r"<%s\b[^>]*>" % tag, svg)
def attr(tag, name):
    m = re.search(r'\b%s="([^"]*)"' % re.escape(name), tag)
    return m.group(1) if m else None

# ── A: P2-1 definition tags + symbol own font-size ───────────────────────────
def def_body(tag, open_tag, child, apply, policy):
    if tag == "symbol":
        return ('<defs>%s%s</symbol></defs>'
                '<g data-scale="%s"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>'
                % (open_tag, child, policy))
    return ('<defs>%s%s</%s></defs>'
            '<g data-scale="%s"><rect x="0" y="0" width="100" height="80" fill="#369" %s/></g>'
            % (open_tag, child, tag, policy, apply))

def family_a():
    TEXTA = '<text x="10" y="20" fill="#000" font-family="Arial">A</text>'
    STOPS = '<stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/>'
    specs = [
        # (tag, open attr, child, apply, xy expected, whether verbatim)
        ("mask", '<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80" %s>',
         '<rect x="0" y="0" width="100" height="80" fill="#fff"/>' + TEXTA, 'mask="url(#m)"', "24", False),
        ("mask", '<mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1" %s>',
         '<rect x="0" y="0" width="1" height="1" fill="#fff"/><text x="0.1" y="0.5" fill="#000" font-family="Arial">A</text>',
         'mask="url(#m)"', "12", True),
        ("clipPath", '<clipPath id="c" %s>', TEXTA, 'clip-path="url(#c)"', "24", False),
        ("clipPath", '<clipPath id="c" clipPathUnits="objectBoundingBox" %s>',
         '<text x="0.1" y="0.5" font-family="Arial">A</text>', 'clip-path="url(#c)"', "12", True),
        ("pattern", '<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" %s>',
         '<text x="1" y="5" fill="#000" font-family="Arial">A</text>', 'fill="url(#p)"', "24", False),
        ("pattern", '<pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10" %s>',
         '<text x="1" y="5" fill="#000" font-family="Arial">A</text>', 'fill="url(#p)"', "12", True),
        ("marker", '<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" %s>',
         '<text x="0" y="20" fill="#000" font-family="Arial">A</text>',
         'marker-end="url(#mk)" stroke="#000" stroke-width="2"', "24", False),
        ("marker", '<marker id="mk" markerWidth="40" markerHeight="40" refX="0" refY="20" %s>',
         '<text x="0" y="20" fill="#000" font-family="Arial">A</text>',
         'marker-end="url(#mk)" stroke="#000" stroke-width="2"', "12", True),
        ("marker", '<marker id="mk" markerUnits="userSpaceOnUse" markerWidth="40" markerHeight="40" refX="0" refY="20" viewBox="0 0 40 40" %s>',
         '<text x="0" y="20" fill="#000" font-family="Arial">A</text>',
         'marker-end="url(#mk)" stroke="#000" stroke-width="2"', "12", True),
        ("filter", '<filter id="f" %s>', '<feGaussianBlur stdDeviation="2"/>', 'filter="url(#f)"', "24", False),
        ("linearGradient", '<linearGradient id="lg" gradientUnits="userSpaceOnUse" %s>', STOPS, 'fill="url(#lg)"', "24", False),
        ("linearGradient", '<linearGradient id="lg" %s>', STOPS, 'fill="url(#lg)"', "12", True),
        ("radialGradient", '<radialGradient id="rg" gradientUnits="userSpaceOnUse" %s>', STOPS, 'fill="url(#rg)"', "24", False),
        ("radialGradient", '<radialGradient id="rg" %s>', STOPS, 'fill="url(#rg)"', "12", True),
        ("symbol", '<symbol id="s" %s>', '<text x="0" y="10" fill="#000" font-family="Arial">A</text>', "", "24", False),
        ("symbol", '<symbol id="s" viewBox="0 0 10 10" %s>', '<text x="1" y="8" fill="#000" font-family="Arial">A</text>', "", "12", True),
    ]
    for idx, (tag, tmpl, child, apply, xy_want, verbatim) in enumerate(specs):
        ok = True; detail = []
        for policy in ("position", "none", "xy"):
            # R75 P2-1: a symbol without a viewBox follows the panel policy like
            # its child text, so its own font-size is 24 under position too.
            if policy == "xy":
                want = xy_want
            elif policy == "position" and tag == "symbol" and not verbatim:
                want = "24"
            else:
                want = "12"
            for kind, attr_txt, want_val in (("attr", 'font-size="12"', want),
                                             ("style", 'style="font-size: 12px"', "font-size: %spx" % want)):
                open_tag = tmpl % attr_txt
                body = def_body(tag, open_tag, child, apply, policy)
                name = "a%d-%s-%s-%s" % (idx, tag, policy, kind)
                r, out = compose(BIN, svg_text(body), name)
                svg = out.read_text() if r.returncode == 0 and out.exists() else ""
                el = tags(svg, tag)[0] if tags(svg, tag) else ""
                got = attr(el, "font-size" if kind == "attr" else "style")
                if not (r.returncode == 0 and got == want_val):
                    ok = False; detail.append((policy, kind, want_val, got, r.stderr[:80]))
        check(ok, "A/%s %s own %s follows body policy (pos/none 12, xy %s; no-viewBox symbol pos 24)" % (
            tag, "verbatim" if verbatim else "user-space", "attr/style", xy_want), detail)

    # d1render oracle: filter, symbol viewBox, viewBox pattern.
    # 1) viewBox pattern under xy: 12 matches source-scale oracle 0/0; 24 differs (5502,255).
    pat_src = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" '
               'viewBox="0 0 10 10" font-size="12"><text x="1" y="5" font-family="Arial" fill="#000">A</text>'
               '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>')
    pat_or12 = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="60" height="60" '
                'viewBox="0 0 10 10" font-size="12"><text x="1" y="5" font-family="Arial" fill="#000">A</text>'
                '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="200" height="160" fill="url(#p)"/></g>')
    pat_or24 = pat_or12.replace('font-size="12"', 'font-size="24"')
    r, out = compose(BIN, svg_text(pat_src), "a-pat-vb-oracle")
    pn = render(out.read_text(), "a-pat-new") if r.returncode == 0 and out.exists() else None
    po12 = render(svg_text(pat_or12, 200, 160), "a-pat-or12")
    po24 = render(svg_text(pat_or24, 200, 160), "a-pat-or24")
    d12 = xor(gray(pn)[2], gray(po12)[2]) if pn and po12 else None
    d24 = xor(gray(pn)[2], gray(po24)[2]) if pn and po24 else None
    check(r.returncode == 0 and pn and po12 and po24 and d12 == (0, 0) and d24 and d24[0] > 0,
          "A/oracle viewBox pattern xy own font-size 12 matches oracle 0/0 (24 differs %s)" % (d24,),
          (r.returncode, d12, d24))

    # 2) symbol viewBox under xy: 12 matches 0/0; 24 differs (1660,255).
    sym_src = ('<defs><symbol id="s" viewBox="0 0 10 10" font-size="12"><text x="1" y="8" font-family="Arial" fill="#000">A</text>'
               '</symbol></defs><g data-scale="xy"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>')
    sym_or12 = ('<defs><symbol id="s" viewBox="0 0 10 10" font-size="12"><text x="1" y="8" font-family="Arial" fill="#000">A</text>'
                '</symbol></defs><g data-scale="xy"><use href="#s" x="20" y="20" width="80" height="80" fill="#000"/></g>')
    sym_or24 = sym_or12.replace('font-size="12"', 'font-size="24"')
    r, out = compose(BIN, svg_text(sym_src), "a-sym-vb-oracle")
    pn = render(out.read_text(), "a-sym-new") if r.returncode == 0 and out.exists() else None
    po12 = render(svg_text(sym_or12, 200, 160), "a-sym-or12")
    po24 = render(svg_text(sym_or24, 200, 160), "a-sym-or24")
    d12 = xor(gray(pn)[2], gray(po12)[2]) if pn and po12 else None
    d24 = xor(gray(pn)[2], gray(po24)[2]) if pn and po24 else None
    check(r.returncode == 0 and pn and po12 and po24 and d12 == (0, 0) and d24 and d24[0] > 0,
          "A/oracle symbol viewBox xy own font-size 12 matches oracle 0/0 (24 differs %s)" % (d24,),
          (r.returncode, d12, d24))

    # 3) filter: own font-size stays 12 under position (not 24); rendered pixels
    # equal the scaled oracle carrying font-size 12 (filter font-size itself is
    # not painted, oracle 12 vs 24 is pixel-identical; the attribute assertion
    # carries the teeth).
    flt_src = ('<defs><filter id="f" font-size="12"><feGaussianBlur stdDeviation="2"/></filter></defs>'
               '<g data-scale="position"><rect x="20" y="20" width="60" height="40" fill="#369" filter="url(#f)"/></g>')
    flt_or = ('<defs><filter id="f" font-size="12"><feGaussianBlur stdDeviation="2"/></filter></defs>'
              '<rect x="40" y="40" width="60" height="40" fill="#369" filter="url(#f)"/>')
    r, out = compose(BIN, svg_text(flt_src), "a-flt-oracle")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    fs = attr(tags(svg, "filter")[0], "font-size") if tags(svg, "filter") else None
    pn = render(svg, "a-flt-new") if svg else None
    po = render(svg_text(flt_or, 200, 160), "a-flt-or")
    # oracle 12 and 24 pixel identity measured in report; here assert 12 attr + rc + render ok
    check(r.returncode == 0 and fs == "12" and pn and po and xor(gray(pn)[2], gray(po)[2]) == (0, 0),
          "A/oracle filter own font-size 12 under position, renders identically", (r.returncode, fs))

    # 4) mask objectBoundingBox under xy keeps 12; d1render oracle 0/0 (pin 24 diff 13,204)
    obb_src = ('<defs><mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1" font-size="12">'
               '<rect x="0" y="0" width="1" height="1" fill="#fff"/>'
               '<text x="0.01" y="0.06" fill="#000" font-family="Arial">A</text></mask></defs>'
               '<g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>')
    r, out = compose(BIN, svg_text(obb_src), "a-obb-oracle")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    mfs = attr(tags(svg, "mask")[0], "font-size") if tags(svg, "mask") else None
    check(r.returncode == 0 and mfs == "12", "A/mask objectBoundingBox xy own font-size stays 12", mfs)

    # 5) <defs><g><text> via <use> under position still scales to 24 (in_defs not gated)
    dg = ('<defs><g id="g" font-size="12"><text x="10" y="40" font-family="Arial">A</text></g></defs>'
          '<g data-scale="position"><use href="#g"/></g>')
    r, out = compose(BIN, svg_text(dg), "a-defs-g")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    gs = [t for t in tags(svg, "g") if "font-size=" in t]
    gfs = attr(gs[0], "font-size") if gs else None
    check(r.returncode == 0 and gfs == "24", "A/<defs><g font-size=12> via use under position still 24 (in_defs not gated)", gfs)

# ── B: P2-2 W7 wording and scope ─────────────────────────────────────────────
def family_b():
    wm = (ROOT / "ARCHITECTURE/warnings.md").read_text()
    check("任何策略" in wm and "position" in wm and "inline style" in wm and "R74" in wm,
          "B1 warnings.md W7 states non-text nan warns under any policy incl position/none and both paths")
    for policy in ("xy", "x", "y", "position", "none"):
        ok = True; detail = []
        for kind, a in (("attr", 'font-size="nan"'), ("style", 'style="font-size: nan"')):
            body = ('<g data-scale="%s" %s><text x="10" y="40" font-family="Arial">A</text></g>'
                    % (policy, a))
            name = "b-%s-%s" % (policy, kind)
            r, out = compose(BIN, svg_text(body), name)
            svg = out.read_text() if r.returncode == 0 and out.exists() else ""
            gs = [t for t in tags(svg, "g") if "data-scale=" in t]
            g = gs[0] if gs else ""
            got = attr(g, "font-size" if kind == "attr" else "style")
            if kind == "attr":
                warn = ("could not be rewritten, kept verbatim" in r.stderr
                        and '<g font-size>' in r.stderr and 'non-finite number "nan"' in r.stderr)
                val = got == "nan"
            else:
                warn = ('style token "nan" kept verbatim: not finite' in r.stderr
                        and "<g font-size>" in r.stderr)
                val = got == "font-size: nan"
            if not (r.returncode == 0 and warn and val):
                ok = False; detail.append((kind, r.returncode, got, r.stderr[:120]))
        check(ok, "B2 <g %s font-size=nan> warns W7 and keeps value under %s" % ("attr/style", policy), detail)

# ── C: P3 leading-zero ids + R73 meta ────────────────────────────────────────
def family_c():
    for id in ("svg_grid-panel01", "svg_grid-panel0", "svg_grid-cell00"):
        inp = TMP / ("c-%s.svg" % id)
        inp.write_text(svg_text('<g id="%s" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>' % id))
        out = TMP / ("c-%s-out.svg" % id)
        r = plot(BIN, ["--input", inp, "--output", out, "--width", "100", "--height", "80"])
        svg = out.read_text() if r.returncode == 0 and out.exists() else ""
        check(r.returncode == 0 and '<g id="svg_grid-panel1">' in svg and '<g id="svg_grid-cell1">' in svg
              and ('id="svg-grid-cell0-%s"' % id) in svg,
              "C1 leading-zero id %s is not a wrapper (wrapped + namespaced)" % id, (r.returncode, svg[:300]))
    inp = TMP / "c-X-panel2.svg"
    inp.write_text(svg_text('<g id="X-svg_grid-panel2"><g data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g></g>'))
    out = TMP / "c-X-panel2-out.svg"
    r = plot(BIN, ["--input", inp, "--output", out, "--width", "100", "--height", "80"])
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    check(r.returncode == 0 and svg.count('<g id="X-svg_grid-panel2">') == 1
          and '<g id="svg_grid-panel1"' not in svg,
          "C2 namespaced X-svg_grid-panel2 stays a wrapper (reused, not re-wrapped)", (r.returncode, svg[:250]))
    inp = TMP / "c-X-labels3.svg"
    inp.write_text(svg_text('<g id="X-svg_grid-labels3"><text x="10" y="20">A</text></g>'))
    out = TMP / "c-X-labels3-out.svg"
    r = plot(BIN, ["--input", inp, "--output", out, "--width", "100", "--height", "80"])
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    check(r.returncode == 0 and svg.count('<g id="X-svg_grid-labels3">') == 1,
          "C3 namespaced X-svg_grid-labels3 stays a wrapper (rsplit_once rule)", (r.returncode, svg[:250]))
    r73meta = (ROOT / "docs/PITFALLS/round-data/R73/meta.toml").read_text()
    check("+9 lib 单测" in r73meta and "tests_r73.rs 8 条 + `src/groups.rs` 1 条" in r73meta,
          "C4 R73 meta amendment records +9 lib (8 tests_r73 + 1 groups.rs)", "")
    check("R73 +12 注释" in r73meta and "不存在" in r73meta and "R73 加 9 条" in r73meta,
          "C5 R73 meta amendment corrects non-existent '+12 注释' (actual R73 加 9 条)", "")
    r73test = (ROOT / "docs/PITFALLS/round-data/R73/test.py").read_text()
    check("mask\" | \"clipPath\" | \"pattern\" | \"marker" not in r73test
          and "nlib >= 558" in r73test and "919" in r73test,
          "C6 R73 evidence has no stale four-tag is_def assertion; count snapshot 919", "")
    r70b = (ROOT / "docs/PITFALLS/round-data/R70b/test.py").read_text()
    check('"R73 加 9 条" in r19' in r70b and '"R74 加 6 条" in r19' in r70b
          and '"unittests src/lib.rs": 558' in r70b,
          "C7 R70b D1 snapshot consistent with 919/558 and R73/R74 notes", "")

# ── D: counts/docs/sizes ─────────────────────────────────────────────────────
def family_d():
    lib = subprocess.run(["cargo", "test", "--offline", "--lib", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    sel = subprocess.run(["cargo", "test", "--offline", "--test", "selftest", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    bins = subprocess.run(["cargo", "test", "--offline", "--bins", "--", "--list"], cwd=ROOT, capture_output=True, text=True)
    nlib = len([l for l in lib.stdout.splitlines() if l.endswith(": test")])
    nsel = len([l for l in sel.stdout.splitlines() if l.endswith(": test")])
    nbin = len([l for l in bins.stdout.splitlines() if l.endswith(": test")])
    check(nlib >= 558 and nsel >= 282 and nbin >= 79 and nlib + nbin + nsel >= 919,
          "D1 cargo test count only increased (lib=%d bins=%d selftest=%d, total=%d)" % (nlib, nbin, nsel, nlib+nbin+nsel))
    r19 = (ROOT / "docs/PITFALLS/round-data/R19/test.py").read_text()
    check(re.search(r"^BASELINE = 919\b", r19, re.M) is not None and '"unittests src/lib.rs": 558' in r19
          and '"unittests src/main.rs": 79' in r19 and '"tests/selftest/main.rs": 282' in r19,
          "D2 R19 snapshot updated to 919/558/79/282")
    big = [(str(p.relative_to(ROOT)), p.stat().st_size) for p in (ROOT / "src").rglob("*.rs") if p.stat().st_size > 20000]
    check(not big, "D3 all src/*.rs <= 20000 B", big)
    docs = [(rel, (ROOT / rel).stat().st_size) for rel in
            ("ARCHITECTURE/tag-protocol.md", "ARCHITECTURE/layout.md", "ARCHITECTURE/warnings.md",
             "docs/general-figure-guide/SKILL.md", "docs/general-figure-guide/references/02a_svg_grid_assembly.md")]
    check(all(s <= 20000 for _, s in docs), "D4 docs <= 20000 B", docs)
    guide = ROOT / "docs/general-figure-guide"; mirror = ROOT.parent / "manuscripts_skills/general-figure-guide"
    r = subprocess.run(["diff", "-rq", str(guide), str(mirror)], capture_output=True, text=True)
    check(r.returncode == 0 and r.stdout.strip() == "", "D5 guide canonical/mirror diff -rq empty", r.stdout[:200])
    src = (ROOT / "docs/PITFALLS/round-data/R74/test.py").read_text()
    bad_or = "or " + "True"
    bad_self = "lines[0] == " + "lines[0]"
    check(bad_or not in src and bad_self not in src
          and not re.search(r"for\s+[^\n]*:\s*\n\s*pass", src),
          "D6 R74 evidence has no tautological or-True/self-comparison assertions")
    meta = (ROOT / "docs/PITFALLS/round-data/R74/meta.toml").read_text()
    check('id = "R74"' in meta and "amendments" in meta,
          "D7 R74 meta present with amendments (append-only)")

# ── T: teeth against pinned pre-R74 binary ───────────────────────────────────
def family_t():
    # filter under position: pin scales own font-size 12->24
    body = ('<defs><filter id="f" font-size="12"><feGaussianBlur stdDeviation="2"/></filter></defs>'
            '<g data-scale="position"><rect x="20" y="20" width="60" height="40" fill="#369" filter="url(#f)"/></g>')
    r, out = compose(PIN, svg_text(body), "t-filter-pin")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    fs = attr(tags(svg, "filter")[0], "font-size") if tags(svg, "filter") else None
    check(r.returncode == 0 and fs == "24",
          "T1 teeth: pin scales <filter> own font-size 12->24 under position (A red on pin)", fs)
    body = ('<defs><symbol id="s" viewBox="0 0 10 10" font-size="12"><text x="1" y="8" font-family="Arial" fill="#000">A</text>'
            '</symbol></defs><g data-scale="xy"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>')
    r, out = compose(PIN, svg_text(body), "t-symbol-pin")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    fs = attr(tags(svg, "symbol")[0], "font-size") if tags(svg, "symbol") else None
    check(r.returncode == 0 and fs == "24",
          "T2 teeth: pin scales <symbol viewBox> own font-size 12->24 under xy (A red on pin)", fs)
    body = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10" font-size="12">'
            '<text x="1" y="5" fill="#000" font-family="Arial">A</text></pattern></defs>'
            '<g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>')
    r, out = compose(PIN, svg_text(body), "t-pattern-pin")
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    fs = attr(tags(svg, "pattern")[0], "font-size") if tags(svg, "pattern") else None
    check(r.returncode == 0 and fs == "24",
          "T3 teeth: pin scales viewBox <pattern> own font-size 12->24 under xy (A red on pin)", fs)
    inp = TMP / "c-svg_grid-panel01.svg"
    if not inp.exists():
        inp.write_text(svg_text('<g id="svg_grid-panel01" data-scale="xy"><rect x="10" y="10" width="20" height="20" fill="#000"/></g>'))
    out = TMP / "t-panel01-pin.svg"
    r = plot(PIN, ["--input", inp, "--output", out, "--width", "100", "--height", "80"])
    svg = out.read_text() if r.returncode == 0 and out.exists() else ""
    check(r.returncode == 0 and '<g id="svg_grid-panel1">' not in svg,
          "T4 teeth: pin mis-reuses svg_grid-panel01 as a product (C red on pin)", svg[:200])
    check(PIN.is_file(), "T5 pinned binary present", str(PIN))

def main():
    if not BIN.is_file():
        print("FAIL missing binary:", BIN); return 2
    if not PIN.is_file():
        print("FAIL missing pin binary:", PIN); return 2
    if not RENDER.is_file():
        print("FAIL missing renderer:", RENDER); return 2
    for fam in (family_a, family_b, family_c, family_d, family_t):
        print("\n== %s ==" % fam.__name__)
        fam()
    print("\nTOTAL: %d passed, %d failed (tmp %s)" % (len(PASSED), len(FAILED), TMP))
    return 0 if not FAILED else 1

if __name__ == "__main__":
    sys.exit(main())
