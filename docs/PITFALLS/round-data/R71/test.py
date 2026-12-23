#!/usr/bin/env python3
"""R71 evidence — <text>/<tspan> font-size and textLength scale with the panel.

R71 contract (ARCHITECTURE/tag-protocol.md): resizing a figure looks like scaling
an image. `<text>`/`<tspan>` `font-size` (attribute and inline style) and
`textLength` scale with the panel: `xy`/`position` by the geometric mean
sqrt(sx*sy), `x` by sx, `y` by sy, `none` does not scale. `circle r` and
`stroke-width` keep their old position/none behaviour; definition bodies keep
their R58 policy (viewBox pattern stays verbatim, position-hosted pattern body
stays verbatim, xy body scales); `--labels` letters are generated after the
transform and are not scaled again.

Families
  A  CLI attributes (plot-grid, source 100x80): xy/position 12->24, none 12,
     x 24 (sx=2), y 48 (sy=4), anisotropic xy/position 33.941 = 12*sqrt(8);
     style `font-size: 12px` -> 24px; tspan 12->24; textLength 50px->100px
     (px kept) and bare 50->100; `1.5em` and `120%` stay verbatim; garbage
     stays verbatim rc=0; pattern body xy 12->24, viewBox pattern 12, position
     pattern body 12; --labels letter is 2.7% of canvas width, not scaled twice.
  B  d1render pixel measurement (D1_FONT_DIR=fontlib; oracle
     `<g transform="scale(sx sy)">`): s=2 xy/position/style/tspan/textLength
     xor 0 and ink 327/327/327/327/323 (none 87 unchanged); definition
     pattern body xor 0; anisotropic 60x40->240x200 uses geometric mean
     53.666 (residual xor 2539/maxdiff 255, ink 1630 vs oracle 1621; honest);
     relative `1.5em` / `120%` left verbatim (no double scale; residual xor
     1027/711); converted panel (convert -> plot-grid 2x) text 24 while
     circle r stays 5.
  C  end-to-end user case: tests/user_tests/raw/pandamap_ALB_A.svg +
     _B.svg with `--width 2000` vs default: new legend text scales by
     canvas ratio 2000/1200 (16 -> 18.622; default 11.173), labels 27.027 /
     54.054 (2.7% of canvas width, not double-multiplied), geometry bbox grows
     ~2000/1200, renderer ink changes; pin keeps legend text at 16/10/9.
  D  docs and snapshots: tag-protocol new contract; warnings note wording;
     ARCHITECTURE.md and 02a guide <= 20000 B; R19 BASELINE 869 / COUNTS
     524/79/266, R57/R64b/R67 869/524; new source files <= 20000 B.
  T  teeth against the pinned pre-R71 binary `/tmp/r71_before_bin` (env
     SVG_GRID_PIN_BIN): base keeps xy/position/style/tspan/textLength at 12 /
     12px / 50px and the user-case w2000 legend at 16/10/9, so A/B/C are red
     on base.

Run: python3 docs/PITFALLS/round-data/R71/test.py
     SVG_GRID_BIN=/tmp/r71_before_bin python3 docs/PITFALLS/round-data/R71/test.py  # red (A/B/C)
     SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R71/test.py                 # rc=2
Exit: 0 all green, 1 at least one check red, 2 missing binary/pin/renderer.
"""
import os
import re
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN = Path(os.environ.get(
    "SVG_GRID_PIN_BIN",
    "/tmp/r71_before_bin/svg_grid"
    if Path("/tmp/r71_before_bin/svg_grid").is_file()
    else ("/tmp/r71_before_bin" if Path("/tmp/r71_before_bin").is_file()
          else "/tmp/r71probe/svg_grid_before")))
RENDER = Path(os.environ.get(
    "SVG_GRID_RENDER_BIN", "/tmp/d1_eval/render/target/release/d1render"))
FONT = ROOT / "fontlib"
TMP = Path(tempfile.mkdtemp(prefix="r71-evidence-"))
PASSED, FAILED = [], []
RENV = dict(os.environ, D1_FONT_DIR=str(FONT))


def check(ok, label, detail=""):
    (PASSED if ok else FAILED).append(label)
    print(("PASS " if ok else "FAIL ") + label
          + (("  [%s]" % (detail,)) if detail and not ok else ""))
    return ok


def read_png(path):
    data = Path(path).read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos, w, h, idat, ct = 8, None, None, b"", None
    while pos < len(data):
        ln = struct.unpack(">I", data[pos:pos + 4])[0]
        typ = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + ln]
        pos += 12 + ln
        if typ == b"IHDR":
            w, h, _, ct = struct.unpack(">IIBB", body[:10])
        elif typ == b"IDAT":
            idat += body
    raw = zlib.decompress(idat)
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[ct]
    stride = w * ch + 1
    rows, prev = [], bytearray(w * ch)
    for y in range(h):
        ft = raw[y * stride]
        line = bytearray(raw[y * stride + 1:(y + 1) * stride])
        for i in range(len(line)):
            a = line[i - ch] if i >= ch else 0
            b = prev[i]
            c = prev[i - ch] if i >= ch else 0
            if ft == 1:
                line[i] = (line[i] + a) & 255
            elif ft == 2:
                line[i] = (line[i] + b) & 255
            elif ft == 3:
                line[i] = (line[i] + ((a + b) // 2)) & 255
            elif ft == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, ch, rows


def gray(path):
    w, h, ch, rows = read_png(path)
    px = []
    for r in rows:
        row = []
        for x in range(w):
            if ch >= 3:
                R, G, B = r[x * ch], r[x * ch + 1], r[x * ch + 2]
                A = r[x * ch + 3] if ch == 4 else 255
                row.append(255 if A == 0 else min(R, G, B))
            else:
                row.append(r[x * ch])
        px.append(row)
    return w, h, px


def ink(px):
    return sum(1 for row in px for v in row if v < 128)


def xor(pa, pb):
    h, w = len(pa), len(pa[0])
    if len(pb) != h or len(pb[0]) != w:
        return None, None
    d = mx = 0
    for y in range(h):
        for x in range(w):
            dd = abs(pa[y][x] - pb[y][x])
            if dd:
                d += 1
            if dd > mx:
                mx = dd
    return d, mx


def render(svg, png, scale=1.0):
    r = subprocess.run([str(RENDER), str(svg), str(png), str(scale)],
                       capture_output=True, text=True, env=RENV)
    return r.returncode == 0


def svg_text(inner, w=100, h=80):
    return ('<svg width="%d" height="%d" viewBox="0 0 %d %d" '
            'xmlns="http://www.w3.org/2000/svg">\n%s\n</svg>\n' % (w, h, w, h, inner))


def plot(binary, src, out, width, height=None, extra=None, margin="0", ncol=1):
    args = [str(binary), "plot-grid", "--input", str(src), "--output", str(out),
            "--width", str(width), "--ncol", str(ncol),
            "--plot-margin", margin]
    if height is not None:
        args += ["--height", str(height)]
    if extra:
        args += extra
    r = subprocess.run(args, capture_output=True, text=True)
    return r, out


def case(name, inner, cellw=200, cellh=160, srcw=100, srch=80,
         oracle_inner=None, binary=None, oracle_sx=None, oracle_sy=None):
    """Compose a source panel into a cell and render it against the scaled oracle."""
    binary = binary or BIN
    src = TMP / (name + "-src.svg")
    src.write_text(svg_text(inner, srcw, srch))
    sx = oracle_sx if oracle_sx is not None else cellw / srcw
    sy = oracle_sy if oracle_sy is not None else cellh / srch
    body = oracle_inner if oracle_inner is not None else inner
    orc = TMP / (name + "-orc.svg")
    orc.write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" '
        'viewBox="0 0 %d %d"><rect width="100%%" height="100%%" fill="white"/>'
        '<g transform="scale(%g %g)">%s</g></svg>'
        % (cellw, cellh, cellw, cellh, sx, sy, body))
    assert render(orc, TMP / (name + "-orc.png"), 1.0), "oracle render failed"
    ow, oh, opx = gray(TMP / (name + "-orc.png"))
    out = TMP / (name + "-out.svg")
    r, out = plot(binary, src, out, cellw, cellh)
    if r.returncode != 0:
        return None, "rc=%d %s" % (r.returncode, r.stderr[:120])
    if not render(out, TMP / (name + "-out.png"), 1.0):
        return out.read_text(), "render failed"
    gw, gh, gpx = gray(TMP / (name + "-out.png"))
    if (ow, oh) != (gw, gh):
        return out.read_text(), "size %dx%d != oracle %dx%d" % (gw, gh, ow, oh)
    return out.read_text(), {"diff": xor(opx, gpx), "ink": ink(gpx), "oink": ink(opx)}


def tags(svg, tag="text"):
    return re.findall(r"<%s\b[^>]*>" % tag, svg)


def attr(tag, name):
    m = re.search(r'\b%s="([^"]*)"' % re.escape(name), tag)
    return m.group(1) if m else None


def style_fs(svg):
    return [float(x) for x in re.findall(r'font-size:\s*([0-9.]+)px', svg)]


# ── A: CLI attributes ────────────────────────────────────────────────────────
TXT = '<text x="10" y="50" font-size="12" font-family="Arial">Hello</text>'


def pol(inner):
    return '<g data-scale="%s">%s</g>' % (inner[0], inner[1])


def family_a():
    def one(name, inner, width=200, height=160, srcw=100, srch=80):
        src = TMP / ("a-%s-src.svg" % name)
        src.write_text(svg_text(inner, srcw, srch))
        out = TMP / ("a-%s.svg" % name)
        r, out = plot(BIN, src, out, width, height)
        check(r.returncode == 0, "A0 %s rc=0" % name, r.stderr[:160])
        return out.read_text() if r.returncode == 0 else ""

    s = one("xy", pol(("xy", TXT)))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "24" and attr(t, "x") == "20",
          "A1 xy panel text font-size 12->24, x 10->20", t)

    s = one("pos", pol(("position", TXT)))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "24", "A2 position panel text font-size 12->24", t)

    s = one("none", pol(("none", TXT)))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "12" and attr(t, "x") == "10",
          "A3 none keeps font-size 12 and x 10 (translate only)", t)

    s = one("x", pol(("x", TXT)), 200, 320)
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "24" and attr(t, "y") == "50",
          "A4 x policy uses sx=2 -> font-size 24", t)

    s = one("y", pol(("y", TXT)), 200, 320)
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "48" and attr(t, "x") == "10",
          "A5 y policy uses sy=4 -> font-size 48", t)

    for pol_name in ("xy", "position"):
        s = one("aniso-" + pol_name, pol((pol_name, TXT)), 200, 320)
        t = tags(s)[0] if tags(s) else ""
        check(attr(t, "font-size") == "33.941",
              "A6 %s anisotropic uses geometric mean sqrt(8)*12 = 33.941" % pol_name, t)

    s = one("style", pol(("position",
                         '<text x="10" y="50" style="font-size: 12px" '
                         'font-family="Arial">Hello</text>')))
    t = tags(s)[0] if tags(s) else ""
    check('style="font-size: 24px"' in t, "A7 position inline style 12px -> 24px", t)

    s = one("tspan", pol(("position",
                         '<text x="10" y="50" font-family="Arial">'
                         '<tspan font-size="12">A</tspan></text>')))
    ts = tags(s, "tspan")
    check(ts and attr(ts[0], "font-size") == "24",
          "A8 position tspan font-size 12->24", ts)

    s = one("tl-px", pol(("position",
                         '<text x="10" y="50" font-size="12" textLength="50px" '
                         'text-anchor="start" font-family="Arial">Hello</text>')))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "textLength") == "100px" and attr(t, "font-size") == "24",
          "A9a position textLength 50px -> 100px keeps px suffix; font-size 24", t)

    s = one("tl-bare", pol(("xy",
                           '<text x="10" y="50" textLength="50" '
                           'text-anchor="start" font-family="Arial">Hi</text>')))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "textLength") == "100",
          "A9b xy textLength bare 50 -> 100 (unitless)", t)

    for label, fs_attr in (("em", "1.5em"), ("pct", "120%")):
        s = one("rel-" + label, pol(("xy", (
            '<text x="10" y="50" font-size="%s" font-family="Arial">Hello</text>'
            % fs_attr))))
        t = tags(s)[0] if tags(s) else ""
        check(attr(t, "font-size") == fs_attr,
              "A10a %s relative font-size left verbatim (%s)" % (label, fs_attr), t)
        s = one("rel-style-" + label, pol(("position", (
            '<text x="10" y="50" style="font-size: %s" font-family="Arial">'
            'Hello</text>' % fs_attr))))
        t = tags(s)[0] if tags(s) else ""
        check(("font-size: %s" % fs_attr) in t,
              "A10b %s relative style font-size left verbatim" % label, t)

    s = one("garbage", pol(("xy", (
        '<text x="10" y="50" font-size="abc" textLength="bogus" '
        'font-family="Arial">A</text>'))))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "abc" and attr(t, "textLength") == "bogus",
          "A11 unparseable font-size/textLength stay verbatim (no hard error)", t)

    pat = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="40" '
           'height="20"><text x="2" y="14" font-size="12" font-family="Arial">A'
           '</text></pattern></defs><rect width="100" height="80" fill="url(#p)"/>')
    s = one("pat-xy", pol(("xy", pat)))
    check(any(attr(t, "font-size") == "24" for t in tags(s)),
          "A12a xy pattern body userSpace text scales 12->24", tags(s))
    vb = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="40" '
          'height="20" viewBox="0 0 40 20"><text x="2" y="14" font-size="12" '
          'font-family="Arial">A</text></pattern></defs>'
          '<rect width="100" height="80" fill="url(#p)"/>')
    s = one("pat-vb", pol(("xy", vb)))
    check(any(attr(t, "font-size") == "12" for t in tags(s)),
          "A12b viewBox pattern body text stays 12", tags(s))
    s = one("pat-pos", pol(("position", pat)))
    check(any(attr(t, "font-size") == "12" for t in tags(s)),
          "A12c position-hosted pattern body text stays 12 (body_policy None)", tags(s))

    # --labels: 2.7% of canvas width by design, generated after the transform,
    # not multiplied by the cell scale.
    src = TMP / "a-labels-src.svg"
    src.write_text(svg_text(pol(("position", TXT))))
    out = TMP / "a-labels.svg"
    r = subprocess.run([str(BIN), "plot-grid", "--input", str(src),
                        "--output", str(out), "--width", "1000", "--ncol", "1",
                        "--labels", "A", "--label-fontfamily", "Arial"],
                       capture_output=True, text=True)
    check(r.returncode == 0, "A13a labels run rc=0", r.stderr[:160])
    if r.returncode == 0:
        svg = out.read_text()
        lab = [t for t in tags(svg) if "data-svg-grid-label" in t]
        panel = [t for t in tags(svg) if "data-svg-grid-label" not in t]
        check(bool(lab) and attr(lab[0], "font-size") == "27.027",
              "A13b label font-size is 27.027 (2.7%% of 1000), not cell-scaled", lab)
        check(bool(panel) and attr(panel[0], "font-size") != "27.027"
              and float(attr(panel[0], "font-size") or "0") > 27.027,
              "A13c panel text scales with its cell (s~10), label untouched", panel)


# ── B: renderer measurements ─────────────────────────────────────────────────
def family_b():
    xy = '<g data-scale="xy">%s</g>'
    pos = '<g data-scale="position">%s</g>'
    none = '<g data-scale="none">%s</g>'
    cases = [
        ("b-xy", xy % TXT, 327, 0),
        ("b-pos", pos % TXT, 327, 0),
        ("b-none", none % TXT, 87, 578),
        ("b-style", pos % '<text x="10" y="50" style="font-size: 12px" '
                          'font-family="Arial">Hello</text>', 327, 0),
        ("b-tspan", pos % '<text x="10" y="50" font-family="Arial">'
                          '<tspan x="10" dy="0" font-size="12">Hello</tspan></text>', 327, 0),
    ]
    for name, inner, want_ink, want_diff in cases:
        svg, res = case(name, inner)
        want = (want_diff, 0) if name != "b-none" else (want_diff, 255)
        ok = isinstance(res, dict) and res["diff"] == want and res["ink"] == want_ink
        check(ok, "B %s: diff %s, ink %d (oracle %d) [%s]"
              % (name, want, want_ink, want_ink, res), (svg and tags(svg), res))

    svg, res = case("b-textlen", xy % '<text x="10" y="50" font-size="12" '
                    'textLength="50px" font-family="Arial">Hello</text>')
    check(isinstance(res, dict) and res["diff"] == (0, 0)
          and res["ink"] == 323 and svg and 'textLength="100px"' in svg,
          "B textLength 50px->100px: xor 0/0, ink 323, px kept", (res, svg and tags(svg)))

    pat = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="40" '
           'height="20"><text x="2" y="14" font-size="12" font-family="Arial">A'
           '</text></pattern></defs><rect width="100" height="80" fill="url(#p)"/>')
    svg, res = case("b-pat", xy % pat)
    check(isinstance(res, dict) and res["diff"] == (0, 0) and res["ink"] == 1092,
          "B definition pattern body text xy s=2: xor 0/0 ink 1092", res)

    # anisotropic 60x40 -> 240x200 (sx=4 sy=5): geometric mean 12*sqrt(20)=53.666
    anti = '<g data-scale="position"><text x="6" y="28" font-size="12" ' \
           'font-family="Arial">Hello</text></g>'
    svg, res = case("b-aniso", anti, cellw=240, cellh=200, srcw=60, srch=40)
    fs = float(attr(tags(svg)[0], "font-size")) if svg and tags(svg) else 0
    check(isinstance(res, dict) and abs(fs - 53.666) < 0.01
          and abs(res["diff"][0] - 2539) <= 50
          and abs(res["ink"] - 1630) <= 30
          and abs(res["oink"] - 1621) <= 30,
          "B anisotropic 60x40->240x200: font-size 53.666 (geom mean), "
          "residual xor~2539 maxdiff 255 ink~1630 vs oracle 1621 (honest)", (fs, res, svg and tags(svg)))

    # relative units stay verbatim (no double scale): em leaves ink far below oracle
    svg, res = case("b-em", xy % '<text x="10" y="50" font-size="1.5em" '
                    'font-family="Arial">Hello</text>')
    check(svg and 'font-size="1.5em"' in svg and isinstance(res, dict)
          and res["ink"] == 188 and res["oink"] == 728 and res["diff"][0] == 1027,
          "B em 1.5em left verbatim (residual xor 1027, ink 188 vs oracle 728; "
          "multiplying would double-scale)", (res, svg and tags(svg)))
    svg, res = case("b-pct", xy % '<text x="10" y="50" style="font-size: 120%" '
                    'font-family="Arial">Hello</text>')
    check(svg and "font-size: 120%" in svg and isinstance(res, dict)
          and res["ink"] == 127 and res["oink"] == 440 and res["diff"][0] == 711,
          "B 120% style left verbatim (residual xor 711, ink 127 vs oracle 440)",
          (res, svg and tags(svg)))

    # converted panel (convert -> plot-grid 2x): text scales, circle r stays 5
    raw = TMP / "b-conv-raw.svg"
    raw.write_text(svg_text(
        '<rect x="0" y="0" width="100" height="80" fill="#ffffff" stroke="none"/>'
        '<g><text x="10" y="30" font-size="12" font-family="Arial">Hello</text>'
        '<circle cx="50" cy="50" r="5" fill="#000000"/></g>'))
    conv = TMP / "b-conv.svg"
    r = subprocess.run([str(BIN), "convert", "--input", str(raw),
                        "--output", str(conv)], capture_output=True, text=True)
    check(r.returncode == 0, "B convert panel rc=0", r.stderr[:160])
    if r.returncode == 0:
        out = TMP / "b-conv-2x.svg"
        r2, out = plot(BIN, conv, out, 200, 160)
        svg = out.read_text() if r2.returncode == 0 else ""
        t = tags(svg)[0] if tags(svg) else ""
        c = tags(svg, "circle")[0] if tags(svg, "circle") else ""
        ok_render = (r2.returncode == 0 and render(out, TMP / "b-conv-2x.png", 1.0))
        inked = ink(gray(TMP / "b-conv-2x.png")[2]) if ok_render else -1
        check(r2.returncode == 0 and attr(t, "font-size") == "24"
              and attr(c, "r") == "5" and inked == 407,
              "B convert -> plot-grid 2x: text 12->24, circle r stays 5, ink 407 (was 167)",
              (r2.returncode, t, c, inked))


# ── C: end-to-end user case ──────────────────────────────────────────────────
def family_c():
    raw_a = ROOT / "tests/user_tests/raw/pandamap_ALB_A.svg"
    raw_b = ROOT / "tests/user_tests/raw/pandamap_ALB_B.svg"
    if not (raw_a.is_file() and raw_b.is_file()):
        check(False, "C0 user fixtures present", (raw_a, raw_b))
        return
    outs = {}
    inks = {}
    for tag, width in (("default", None), ("w2000", "2000")):
        for which, binary in (("new", BIN), ("pin", PIN)):
            out = TMP / ("c-%s-%s.svg" % (tag, which))
            args = [str(binary), "plot-grid", "--input", str(raw_a),
                    "--input", str(raw_b), "--output", str(out),
                    "--label-fontfamily", "Arial", "--labels", "AUTO"]
            if width:
                args += ["--width", width]
            r = subprocess.run(args, capture_output=True, text=True)
            check(r.returncode == 0, "C0 %s %s rc=0" % (tag, which), r.stderr[:160])
            if r.returncode != 0:
                continue
            outs[(tag, which)] = out.read_text()
            if render(out, out.with_suffix(".png"), 1.0):
                inks[(tag, which)] = ink(gray(out.with_suffix(".png"))[2])
            else:
                check(False, "C0 %s %s renders" % (tag, which))

    def legend_fs(svg):
        vals = style_fs(svg)
        return vals

    def label_fs(svg):
        return [attr(t, "font-size") for t in tags(svg) if "data-svg-grid-label" in t]

    new_def = outs.get(("default", "new"), "")
    new_2k = outs.get(("w2000", "new"), "")
    pin_def = outs.get(("default", "pin"), "")
    pin_2k = outs.get(("w2000", "pin"), "")
    ratio = 2000.0 / 1200.0
    check("font-size: 16px" in pin_def and "font-size: 16px" in pin_2k,
          "T/C pin keeps legend text at 16px for both widths")
    check("font-size: 18.622px" in new_2k and "font-size: 11.173px" in new_def
          and "font-size: 16px" not in new_2k,
          "C1 new legend text scales with the canvas: 11.173px (default) -> "
          "18.622px (--width 2000), ratio 1.6667 = 2000/1200")
    fs_def, fs_2k = legend_fs(new_def), legend_fs(new_2k)
    check(fs_def and fs_2k and abs(fs_2k[0] / max(fs_def[0], 1e-9) - ratio) < 0.01,
          "C1b legend font-size ratio equals canvas width ratio", (fs_def[:3], fs_2k[:3]))
    check(label_fs(new_def) == ["32.432", "32.432"]
          and label_fs(new_2k) == ["54.054", "54.054"],
          "C2 labels are 2.7% of canvas width (32.432 / 54.054), no double scale",
          (label_fs(new_def), label_fs(new_2k)))

    def bbox(px):
        xs, ys = [], []
        for y, row in enumerate(px):
            for x, v in enumerate(row):
                if v < 128:
                    xs.append(x)
                    ys.append(y)
        return (min(xs), min(ys), max(xs), max(ys)) if xs else None

    for tag in ("default", "w2000"):
        out = TMP / ("c-%s-new.svg" % tag)
        if render(out, out.with_suffix(".png"), 1.0):
            w, h, px = gray(out.with_suffix(".png"))
            bb = bbox(px)
            check(bb is not None and bb[2] - bb[0] > 0.8 * w,
                  "C3 %s new render ink spans the canvas (bbox %s in %dx%d)" % (tag, bb, w, h), bb)
            inks[("bbox", tag)] = bb
    d_def = inks.get(("bbox", "default"))
    d_2k = inks.get(("bbox", "w2000"))
    if d_def and d_2k:
        wr = (d_2k[2] - d_2k[0]) / float(d_def[2] - d_def[0])
        check(abs(wr - ratio) < 0.08,
              "C3b geometry bbox width ratio ~ 2000/1200 (%.3f vs 1.667)" % wr, (d_def, d_2k))
    check(inks.get(("w2000", "new"), 0) != inks.get(("w2000", "pin"), 0)
          and inks.get(("default", "new"), 0) != inks.get(("default", "pin"), 0),
          "C4 new render ink differs from pin at both widths (text now scales)",
          {k: v for k, v in inks.items() if k[0] in ("default", "w2000")})


# ── D: docs, snapshots, sizes ────────────────────────────────────────────────
def family_d():
    def read(rel):
        p = ROOT / rel
        return p.read_text() if p.is_file() else ""

    tagmd = read("ARCHITECTURE/tag-protocol.md")
    check("font-size` 在任何策略下都不缩放" not in tagmd
          and ("文字缩放（R71 新契约" in tagmd or "文字缩放（R71 新契约，R72 修正定义体边界）" in tagmd)
          and "panel 级文字（`font-size`/`textLength`）按" in tagmd
          and "`none` 不缩放" in tagmd,
          "D1 tag-protocol.md carries the R71 contract (font-size/textLength scale)")
    layout = read("ARCHITECTURE/layout.md")
    check("协议不缩放 font-size 的必然要求" not in layout
          and "文字随面板缩放（R71）" in layout and "几何平均" in layout,
          "D2 layout.md §4 rewritten to R71 (no stale 'never scales font-size' rationale)")
    warn = read("src/warnings/mod.rs")
    check("are stretched" in warn and "font-size/textLength scale with the panel" in warn
          and "never rescaled" not in warn,
          "D3 warnings note says font-size/textLength scale (keeps 'are stretched')")
    wmd = read("ARCHITECTURE/warnings.md")
    check("R71 起 `font-size`/`textLength` 也随面板缩放" in wmd
          and "159 字符" in wmd and "182 字符" not in wmd,
          "D4 warnings.md W1/W2 rows and hint 159 count updated")
    arch = read("ARCHITECTURE.md")
    check("文字随面板缩放（R71）" in arch and "永不缩放 `font-size` ⇒" not in arch
          and len(arch.encode()) <= 20000,
          "D5 ARCHITECTURE.md decision row updated and <= 20000 B",
          len(arch.encode()))
    guide = read("docs/general-figure-guide/references/02a_svg_grid_assembly.md")
    check("group 端**不缩放 `font-size`**" not in guide
          and "文字随面板缩放" in guide and len(guide.encode()) <= 20000
          and len(read("docs/general-figure-guide/SKILL.md").encode()) <= 20000,
          "D6 guide 02a/SKILL updated to R71 and <= 20000 B", len(guide.encode()))
    r19 = read("docs/PITFALLS/round-data/R19/test.py")
    r57 = read("docs/PITFALLS/round-data/R57/test.py")
    r64b = read("docs/PITFALLS/round-data/R64b/test.py")
    r67 = read("docs/PITFALLS/round-data/R67/test.py")
    # R72 moves the shared exact snapshot on to 883/533/271; the R71 note must
    # still be present (R71's own contract check is D1).
    check(re.search(r"^BASELINE = 919\b", r19, re.M) is not None
          and '"unittests src/lib.rs": 558' in r19
          and '"unittests src/main.rs": 79' in r19
          and '"tests/selftest/main.rs": 282' in r19
          and "R71 加 13 条" in r19 and "R72 加 9 条" in r19 and "R73 加 9 条" in r19 and "R74 加 6 条" in r19 and "R75 加 10 条" in r19,
          "D7 R19 snapshot 919 = 558 + 79 + 282 with R71/R72/R73/R74/R75 notes")
    check("919 = 558 + 79 + 282" in r57 and "== baseline == 919" in r57
          and '"unittests src/lib.rs": 558' in r64b
          and "PASS  919 `#[test]`" in r67,
          "D8 R57/R64b/R67 count snapshots updated to 919/558/79/282")
    limits = ["src/transform/text.rs", "src/transform/tests_r71.rs",
              "src/transform/walk.rs", "src/style.rs", "src/warnings/mod.rs",
              "src/convert/cli.rs"]
    sizes = [(p, (ROOT / p).stat().st_size) for p in limits]
    check(all(size <= 20000 for _, size in sizes),
          "D9 changed source files <= 20000 B", sizes)


# ── T: teeth against the pinned pre-R71 binary ───────────────────────────────
def family_t():
    def pin_case(name, inner):
        src = TMP / ("t-%s-src.svg" % name)
        src.write_text(svg_text(inner))
        out = TMP / ("t-%s.svg" % name)
        r, out = plot(PIN, src, out, 200, 160)
        if r.returncode != 0:
            return ""
        return out.read_text()

    s = pin_case("xy", pol(("xy", TXT)))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "12",
          "T1 pin xy keeps font-size 12 — A1 red on pin", t)
    s = pin_case("pos", pol(("position", TXT)))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "font-size") == "12",
          "T2 pin position keeps font-size 12 — A2/A7/A9 red on pin", t)
    s = pin_case("style", pol(("position",
                              '<text x="10" y="50" style="font-size: 12px" '
                              'font-family="Arial">Hello</text>')))
    t = tags(s)[0] if tags(s) else ""
    check('style="font-size: 12px"' in t,
          "T3 pin inline style stays 12px — A7 red on pin", t)
    s = pin_case("tspan", pol(("position",
                              '<text x="10" y="50" font-family="Arial">'
                              '<tspan font-size="12">A</tspan></text>')))
    ts = tags(s, "tspan")
    check(ts and attr(ts[0], "font-size") == "12",
          "T4 pin tspan stays 12 — A8 red on pin", ts)
    s = pin_case("tl", pol(("position",
                           '<text x="10" y="50" font-size="12" textLength="50px" '
                           'text-anchor="start" font-family="Arial">Hello</text>')))
    t = tags(s)[0] if tags(s) else ""
    check(attr(t, "textLength") == "50px",
          "T5 pin textLength stays 50px — A9 red on pin", t)
    raw_a = ROOT / "tests/user_tests/raw/pandamap_ALB_A.svg"
    raw_b = ROOT / "tests/user_tests/raw/pandamap_ALB_B.svg"
    if raw_a.is_file() and raw_b.is_file():
        out = TMP / "t-user-pin.svg"
        r = subprocess.run([str(PIN), "plot-grid", "--input", str(raw_a),
                            "--input", str(raw_b), "--output", str(out),
                            "--label-fontfamily", "Arial", "--labels", "AUTO",
                            "--width", "2000"], capture_output=True, text=True)
        svg = out.read_text() if r.returncode == 0 else ""
        check(r.returncode == 0 and "font-size: 16px" in svg
              and "font-size: 18.622px" not in svg,
              "T6 pin user-case w2000 legend stays 16px — C1 red on pin")
    else:
        check(False, "T6 user fixtures present for pin run")


def main():
    for path, label in ((BIN, "SVG_GRID_BIN"), (PIN, "pin binary"),
                        (RENDER, "renderer")):
        if not path.is_file():
            print("missing %s: %s" % (label, path), file=sys.stderr)
            return 2
    if not FONT.is_dir():
        print("missing font dir: %s" % FONT, file=sys.stderr)
        return 2
    print("BIN=%s\nPIN=%s\nRENDER=%s\n" % (BIN, PIN, RENDER))
    family_a()
    family_b()
    family_c()
    family_d()
    family_t()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 0 if not FAILED else 1


if __name__ == "__main__":
    sys.exit(main())
