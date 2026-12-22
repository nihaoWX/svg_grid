#!/usr/bin/env python3
"""R70 evidence — `--plot-margin` is a percentage of the canvas width/height.

Families (old/new/oracle columns in the report)
  A  geometry oracle via `--plan` AND the written SVG: default 1.2% on each axis
     (1200×960, cell 1171.2×936.96, circle 131.52/245.76); 1 value = all four
     sides in %; 4 values = top,right,bottom,left per axis on an explicit
     height; omitted `--height` solves H=(gaps+Σh)/(1−top−bottom) (2 rows+gap
     40: H≈1960.984, not naive rows only); explicit `--height` uses the given H;
     bare `--plot-margin` = default, still "not explicitly given" (plan equal,
     SVG byte-equal; `--plot-margin --width 800` does not eat `--width`);
     `--plot-margin 0` keeps old geometry (200×160 cell); nesting accumulates
     (inner 1.2% + outer 1.2% → 2400×1920, circle 285.527/502.763); the
     automatic letter band lifts the top to max(1.2%·H, band) jointly with H
     (labels + --label-size 20: H≈969.595, cy 255.24, letter y 16); explicit
     --plot-margin 1.2 suppresses the band.
  B  pixel/render oracle with d1render (D1_FONT_DIR=fontlib): default-margin
     circle ink bbox; 10% margin ink bbox; bare renders pixel-identical to
     omitted; nested ink bbox; auto letter band vs explicit 0 (ink bbox at the
     same 20 px label size).
  C  fail-closed: `%` suffix, negative, 1/2/5 values, empty, inf/nan,
     non-number name flag+value; left+right ≥100%, top+bottom ≥100% (omitted
     and explicit height), available_w ≤0 from gap, huge percent; all rc=2,
     one English sentence naming `--plot-margin` + percentage value, no output
     file written; 60+50 on different axes is valid; a later invalid value
     still fails closed.
  D  doctor: 57/0/1; new vs base per-fixture verdict/step/codes/problems
     identical; only ms/svg_bytes/png_bytes/ink_pixels differ (5 ink pixels,
     ≤14 px); stage 2 composes at the natural size (viewBox == tagged size);
     --help + ARCHITECTURE + guide state percentage semantics and no old 24.
  T  teeth: base `/tmp/r70_before_bin` is red on default (24 pt), absolute
     4-values, bare missing value, percent validation (no canvas sentence),
     non-percent 1.2% message, doctor 48-pt canvas; doctor JSON differs.

Run: python3 docs/PITFALLS/round-data/R70/test.py
     SVG_GRID_PIN_BIN=/tmp/r70_before_bin python3 docs/PITFALLS/round-data/R70/test.py  # red
     SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R70/test.py                     # rc=2
Exit: 0 all green, 1 at least one check red, 2 missing binary or pinned artifact.
"""
import json
import os
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r70_before_bin"))
BASE72_BIN = Path(os.environ.get("SVG_GRID_BASE72_BIN", "/tmp/r72_before_bin/svg_grid"))
VIS_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", str(BIN)))
RENDER = Path(os.environ.get(
    "SVG_GRID_RENDER_BIN", "/tmp/d1_eval/render/target/release/d1render"))
FONT_DIR = Path(os.environ.get("D1_FONT_DIR", str(ROOT / "fontlib")))
TMP = Path(tempfile.mkdtemp(prefix="r70-evidence-"))
PASSED, FAILED = [], []

PANEL = """<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<g data-scale="position"><circle cx="10" cy="20" r="3" fill="#000"/></g>
</svg>"""


def check(ok, label, detail=""):
    (PASSED if ok else FAILED).append(label)
    print(("PASS " if ok else "FAIL ") + label
          + (("  [%s]" % (detail,)) if detail and not ok else ""))
    return ok


def panel():
    path = TMP / "p.svg"
    if not path.exists():
        path.write_text(PANEL)
    return path


def run(args, bin_path=None):
    return subprocess.run([str(c) for c in ([bin_path or VIS_BIN] + list(args))],
                          capture_output=True, text=True)


def plot(args, name="out", bin_path=None):
    out = TMP / (name + ".svg")
    if out.exists():
        out.unlink()
    result = run(["plot-grid", "--input", panel(), "--output", out] + list(args),
                 bin_path=bin_path)
    return result, out


def plan(args, bin_path=None):
    result = run(["plot-grid", "--input", panel(), "--plan"] + list(args),
                 bin_path=bin_path)
    if result.returncode != 0:
        return ""
    return result.stdout


def canvas_of(text):
    lines = text.splitlines()
    if not lines or not lines[0].startswith("canvas "):
        return (0.0, 0.0)
    line = lines[0]
    w, h = line[len("canvas "):].split("x")
    return float(w), float(h)


def first_cell(text):
    for line in text.splitlines():
        if line.startswith("#0 ") and "cell " in line:
            start = line.index("cell ") + len("cell ")
            w, h = line[start:].split()[0].split("x")
            return float(w), float(h)
    return (0.0, 0.0)


def svg_root(text):
    return ET.fromstring(text)


def circle_xy(text):
    for node in svg_root(text).iter():
        if node.tag.endswith("circle"):
            return float(node.get("cx")), float(node.get("cy"))
    raise AssertionError("no circle")


def label_y(text):
    for node in svg_root(text).iter():
        if node.tag.endswith("text"):
            return float(node.get("y"))
    raise AssertionError("no label")


def read_png(path):
    data = Path(path).read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    pos, idat, w, h, ct = 8, b"", 0, 0, 6
    while pos < len(data):
        (ln,) = struct.unpack(">I", data[pos:pos + 4])
        typ = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + ln]
        pos += 12 + ln
        if typ == b"IHDR":
            w, h, _bd, ct = struct.unpack(">IIBB", chunk[:10])
        elif typ == b"IDAT":
            idat += chunk
        elif typ == b"IEND":
            break
    raw = zlib.decompress(idat)
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[ct]
    stride = w * bpp
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(h):
        f = raw[i]
        i += 1
        line = bytearray(raw[i:i + stride])
        i += stride
        if f == 1:
            for x in range(bpp, stride):
                line[x] = (line[x] + line[x - bpp]) & 255
        elif f == 2:
            for x in range(stride):
                line[x] = (line[x] + prev[x]) & 255
        elif f == 3:
            for x in range(stride):
                a = line[x - bpp] if x >= bpp else 0
                line[x] = (line[x] + ((a + prev[x]) >> 1)) & 255
        elif f == 4:
            for x in range(stride):
                a = line[x - bpp] if x >= bpp else 0
                b = prev[x]
                c = line[x - bpp] if x >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[x] = (line[x] + pr) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, bpp, rows


def ink_bbox(png):
    w, h, bpp, rows = read_png(png)
    xs, ys, n = [], [], 0
    for y, row in enumerate(rows):
        for x in range(w):
            px = row[x * bpp:x * bpp + 3]
            if bpp == 4:
                a = row[x * bpp + 3]
                px = tuple((c * a + 255 * (255 - a)) // 255 for c in px)
            if px != (255, 255, 255):
                xs.append(x)
                ys.append(y)
                n += 1
    return (min(xs), max(xs), min(ys), max(ys), n) if xs else None


def png_diff(a, b):
    aw, ah, abpp, arows = read_png(a)
    bw, bh, bbpp, brows = read_png(b)
    if (aw, ah) != (bw, bh):
        return None
    worst = 0
    for y in range(ah):
        if arows[y] != brows[y]:
            worst = 1
            for x in range(aw):
                pa = arows[y][x * abpp:x * abpp + 3]
                pb = brows[y][x * bbpp:x * bbpp + 3]
                if pa != pb:
                    worst = max(worst, max(abs(pa[i] - pb[i]) for i in range(3)))
    return worst


def render(svg_path, name):
    assert RENDER.is_file(), "missing renderer: %s" % RENDER
    png = TMP / (name + ".png")
    env = dict(os.environ, D1_FONT_DIR=str(FONT_DIR))
    result = subprocess.run([str(RENDER), str(svg_path), str(png), "1"],
                            capture_output=True, text=True, env=env)
    assert result.returncode == 0, result.stderr[-400:]
    return png


# ── A: geometry oracle (plan + SVG) ───────────────────────────────────────────
def family_a():
    text = plan(["--width", "1200"])
    check(canvas_of(text) == (1200.0, 960.0) and first_cell(text) == (1171.2, 936.96),
          "A1 default 1.2%: plan canvas 1200x960 cell 1171.2x936.96",
          (canvas_of(text), first_cell(text)))
    result, out = plot(["--width", "1200"], "a1")
    svg = out.read_text() if result.returncode == 0 else ""
    xy = circle_xy(svg) if svg else (0, 0)
    check(result.returncode == 0 and svg.startswith('<svg width="1200" height="960"')
          and abs(xy[0] - 131.52) < 0.01 and abs(xy[1] - 245.76) < 0.01,
          "A2 default 1.2%: SVG viewBox 1200x960, circle (131.52,245.76)",
          (result.returncode, xy, result.stderr[:120]))

    text = plan(["--width", "1200", "--plot-margin", "10"])
    check(canvas_of(text) == (1200.0, 960.0) and first_cell(text) == (960.0, 768.0),
          "A3 one value 10%: all four sides 10% (canvas 1200x960 cell 960x768)",
          (canvas_of(text), first_cell(text)))
    result, out = plot(["--width", "1200", "--plot-margin", "10"], "a3")
    xy = circle_xy(out.read_text()) if result.returncode == 0 else (0, 0)
    check(result.returncode == 0 and abs(xy[0] - 216.0) < 0.01 and abs(xy[1] - 288.0) < 0.01,
          "A4 one value 10%: SVG circle (216,288) on the final canvas", xy)

    text = plan(["--width", "1000", "--height", "800", "--plot-margin", "10,20,30,40"])
    check(canvas_of(text) == (1000.0, 800.0) and first_cell(text) == (400.0, 480.0),
          "A5 four values 10,20,30,40 on explicit 1000x800: cell 400x480 "
          "(left 400, right 200, top 80, bottom 240)", (canvas_of(text), first_cell(text)))
    result, out = plot(["--width", "1000", "--height", "800", "--plot-margin", "10,20,30,40"], "a5")
    xy = circle_xy(out.read_text()) if result.returncode == 0 else (0, 0)
    check(result.returncode == 0 and abs(xy[0] - 440.0) < 0.01 and abs(xy[1] - 200.0) < 0.01,
          "A6 four values: SVG circle (440,200) = left 400 + 10×4 / top 80 + 20×6", xy)

    # Omitted height: two panels in one column + gap 40:
    # available_w = 1200×0.976 = 1171.2; row h = 936.96; row_gaps = 40;
    # H = (40 + 2×936.96)/(1−0.024) = 1960.9836 (naive rows only = 1913.92).
    text = run(["plot-grid", "--input", panel(), "--input", panel(), "--width", "1200",
                "--ncol", "1", "--gap", "40", "--plan"]).stdout
    expected_h = (40 + 2 * 936.96) / 0.976
    check(canvas_of(text)[0] == 1200.0 and abs(canvas_of(text)[1] - expected_h) < 0.002
          and abs(canvas_of(text)[1] - (40 + 2 * 936.96)) > 1.0,
          "A7 omitted height solves H=(gaps+Σh)/(1−top−bottom) with 2 rows+gap 40 "
          "(H≈1960.984, differs from naive natural height)", (canvas_of(text), expected_h))

    text = plan(["--width", "1000", "--height", "600", "--plot-margin", "10,20,30,40"])
    check(canvas_of(text) == (1000.0, 600.0) and first_cell(text) == (400.0, 360.0),
          "A8 explicit height uses the given H (not solved): cell 400x360",
          (canvas_of(text), first_cell(text)))

    base = ["--width", "1000", "--labels", "A"]
    omitted = plan(base)
    bare = plan(base + ["--plot-margin"])
    check(omitted == bare,
          "A9 bare --plot-margin = omitted (same plan; default 1.2% and letter band)",
          (omitted.splitlines()[:2], bare.splitlines()[:2]))
    r1, o1 = plot(base, "a9_omitted")
    r2, o2 = plot(base + ["--plot-margin"], "a9_bare")
    check(r1.returncode == 0 and r2.returncode == 0 and o1.read_bytes() == o2.read_bytes(),
          "A10 bare --plot-margin SVG byte-equal to omitted (default + auto band)")
    r3, o3 = plot(["--width", "800", "--plot-margin"], "a9_nextflag")
    check(r3.returncode == 0 and o3.exists()
          and o3.read_text().startswith('<svg width="800"'),
          "A11 `--plot-margin --width 800` treats --width as the next flag, not a value",
          (r3.returncode, r3.stderr[:120]))
    text = plan(["--plot-margin", "--width", "800"])
    check(canvas_of(text) == (800.0, 640.0) and first_cell(text) == (780.8, 624.64),
          "A11b bare flag followed by a flag still parses --width (plan 800x640)",
          text.splitlines()[:1])

    result, out = plot(["--width", "1200", "--labels", "A", "--label-size", "20"], "a12_band")
    svg = out.read_text() if result.returncode == 0 else ""
    root = svg_root(svg) if svg else None
    # band = 20 × (0.75 + 0.25 + 0.05) = 21 > 1.2% × 960 = 11.52
    # H = (936.96 + 21) / 0.988 = 969.5943; cy = 21 + 20×11.712 = 255.24
    h_band = (936.96 + 21.0) / 0.988
    xy = circle_xy(svg) if svg else (0, 0)
    ly = label_y(svg) if svg else 0
    check(result.returncode == 0 and root is not None
          and abs(float(root.get("height")) - h_band) < 0.002
          and abs(xy[1] - 255.24) < 0.01 and ly > 0,
          "A12 letter band max(1.2%H, band)=21 lifts top jointly: H≈969.595, "
          "cy≈255.24, letter y=16>0",
          (root.get("height") if root is not None else None, xy, ly))
    text = plan(["--width", "1200", "--labels", "A", "--label-size", "20"])
    check(abs(canvas_of(text)[1] - h_band) < 0.002,
          "A12b --plan reports the same band-solved H as the SVG", canvas_of(text))
    result, out = plot(["--width", "1200", "--labels", "A", "--label-size", "20",
                        "--plot-margin", "1.2"], "a13_explicit")
    svg = out.read_text() if result.returncode == 0 else ""
    xy = circle_xy(svg) if svg else (0, 0)
    check(result.returncode == 0 and abs(xy[1] - 245.76) < 0.01,
          "A13 explicit --plot-margin 1.2 suppresses the band (cy=245.76, H=960)", xy)

    zero_args = ["--width", "200", "--height", "160", "--ncol", "1", "--plot-margin", "0"]
    text = plan(zero_args)
    check(canvas_of(text) == (200.0, 160.0) and first_cell(text) == (200.0, 160.0),
          "A14 --plot-margin 0 keeps full canvas cell (200x160)", (canvas_of(text), first_cell(text)))

    inner = TMP / "a15_inner.svg"
    result = run(["plot-grid", "--input", panel(), "--output", inner])
    result2 = run(["plot-grid", "--input", inner, "--output", TMP / "a15_outer.svg",
                   "--width", "2400"])
    outer_svg = (TMP / "a15_outer.svg").read_text() if result2.returncode == 0 else ""
    xy = circle_xy(outer_svg) if outer_svg else (0, 0)
    text = plan(["--width", "2400"])
    check(result.returncode == 0 and result2.returncode == 0
          and canvas_of(text) == (2400.0, 1920.0)
          and abs(xy[0] - 285.527) < 0.01 and abs(xy[1] - 502.763) < 0.01,
          "A15 nesting accumulates: inner 1.2% + outer 1.2% (2400x1920, "
          "circle 285.527/502.763)", (xy, text.splitlines()[:1]))


# ── B: pixel/render oracle (d1render) ─────────────────────────────────────────
def family_b():
    if not check(RENDER.is_file(), "B0 reference renderer present", RENDER):
        return
    result, out = plot(["--width", "1200"], "b1")
    if not check(result.returncode == 0, "B1 default plot succeeds", result.stderr[:160]):
        return
    bbox = ink_bbox(render(out, "b1"))
    # Circle r=3 scaled by s=11.712 → r≈35.1 px around (131.52,245.76):
    # measured (128..134, 242..248) — resvg uses r in panel units but only the
    # circle path is kept; the bbox is small, so assert the measured centre.
    check(bbox is not None and 130 <= (bbox[0] + bbox[1]) / 2 <= 133
          and 244 <= (bbox[2] + bbox[3]) / 2 <= 247 and bbox[4] > 10,
          "B1 d1render default 1.2% ink centre ≈ (131,245)",
          bbox)
    result, out = plot(["--width", "1200", "--plot-margin", "10"], "b2")
    bbox2 = ink_bbox(render(out, "b2")) if result.returncode == 0 else None
    check(bbox2 is not None and 214 <= (bbox2[0] + bbox2[1]) / 2 <= 217
          and 286 <= (bbox2[2] + bbox2[3]) / 2 <= 289 and bbox2[4] > 10,
          "B2 d1render 10% margin moves ink centre to ≈ (216,288)", bbox2)
    r1, o1 = plot(["--width", "1200"], "b3_omit")
    r2, o2 = plot(["--width", "1200", "--plot-margin"], "b3_bare")
    d = png_diff(render(o1, "b3a"), render(o2, "b3b")) if r1.returncode == r2.returncode == 0 else -1
    check(d == 0, "B3 bare --plot-margin renders pixel-identical to omitted", d)
    result, inner = plot(["--width", "1200"], "b4_inner")
    outer = TMP / "b4_outer.svg"
    result2 = run(["plot-grid", "--input", inner, "--output", outer, "--width", "2400"])
    bb = ink_bbox(render(outer, "b4")) if result2.returncode == 0 else None
    # circle centre (285.527,502.763)
    check(bb is not None and 284 <= (bb[0] + bb[1]) / 2 <= 287
          and 501 <= (bb[2] + bb[3]) / 2 <= 504 and bb[4] > 10,
          "B4 nested render: ink centre ≈ (285.5,502.8)", bb)
    r_band, zero_svg = plot(["--width", "1200", "--labels", "A", "--label-size", "20",
                             "--plot-margin", "0"], "b5_zero")
    r_auto, auto_svg = plot(["--width", "1200", "--labels", "A", "--label-size", "20"], "b5_auto")
    if check(r_band.returncode == 0 and r_auto.returncode == 0, "B5 label renders succeed"):
        zb = ink_bbox(render(zero_svg, "b5z"))
        za = ink_bbox(render(auto_svg, "b5a"))
        # auto band keeps the letter+circle above y>0 with canvas 970 tall;
        # explicit 0 shrinks the canvas to 960 and the label sits at y=0..;
        # ink top: auto 1 vs zero 0; ink bottom: auto 258 vs zero 242.
        check(za is not None and zb is not None and za == (14, 134, 4, 258, 148)
              and zb == (0, 122, 1, 242, 147),
              "B5 auto letter band ink bbox (14..134, 4..258) vs explicit 0 "
              "(0..122, 1..242)", (za, zb))


# ── C: fail-closed validation ─────────────────────────────────────────────────
def family_c():
    cases = [
        ("100", "left + right = 200.0000%", "100"),
        ("50", "left + right = 100.0000%", "50"),
        ("0,50,0,50", "left + right = 100.0000%", "0,50,0,50"),
        ("60,0,60,0", "top + bottom = 120.0000%", "60,0,60,0"),
        ("60,0,40,0", "top + bottom = 100.0000%", "top_bottom_100_auto"),
        ("60,0,40,0", "top + bottom = 100.0000%", "top_bottom_100_explicit"),
    ]
    for value, needle, label in cases:
        extra = ["--height", "600"] if label.endswith("explicit") else []
        result, out = plot(["--width", "1000", "--plot-margin", value] + extra, "c_" + label)
        err = result.stderr
        check(result.returncode == 2 and "--plot-margin" in err and needle in err
              and not out.exists() and "invalid input" in err,
              "C1 fail-closed %s: rc=2, names flag+percent, no output" % label,
              (result.returncode, err[:200], out.exists()))
    for value, needle, shown in [
        ("1.2%", "without a '%' sign", "1.2%"),
        ("-1", "non-negative", "-1"),
        ("1,2", "one percentage or four", "1,2"),
        ("", "at least one number", 'got ""'),
        ("inf", "finite", "inf"),
        ("nan", "finite", "nan"),
        ("10,foo,20,30", 'got "foo"', "foo"),
        ("1,2,,3,4", "empty value", "1,2,,3,4"),
        (",1,2,3,4", "empty value", ",1,2,3,4"),
        ("1,2,3,4,", "empty value", "1,2,3,4,"),
        ("1,2, ,3,4", "empty value", "1,2, ,3,4"),
        ("-1,2,3,4", "non-negative", "-1"),
        ("1,-2,3,4", "non-negative", "-2"),
        ("1,2,3,4,5", "one percentage or four", "1,2,3,4,5"),
    ]:
        result, out = plot(["--width", "1000", "--plot-margin", value], "c_usage")
        err = result.stderr
        quoted = shown in err
        check(result.returncode == 2 and "--plot-margin" in err and needle in err
              and quoted and not out.exists() and "run `svg_grid --help`" in err,
              "C2 usage %r: rc=2, names flag+value (%s), no output" % (value, shown),
              (result.returncode, err[:200]))
    result, out = plot(["--width", "1200", "--gap", "1200", "--ncol", "2"], "c_gap")
    err = result.stderr
    check(result.returncode == 2 and "--plot-margin" in err and "--gap" in err
          and "no drawable grid area" in err and not out.exists(),
          "C3 available_w<=0 from gap + percent margin fails closed (rc=2)",
          (result.returncode, err[:200]))
    result, out = plot(["--width", "1000", "--plot-margin", "60,50,0,0"], "c_valid")
    check(result.returncode == 0 and out.exists(),
          "C4 60+50 on different axes is valid (left+right=0, top+bottom=0)",
          (result.returncode, result.stderr[:160]))
    result, out = plot(["--width", "1000", "--plot-margin", "1000000"], "c_huge")
    check(result.returncode == 2 and "--plot-margin" in result.stderr
          and "2000000.0000%" in result.stderr and not out.exists(),
          "C5 huge percent fails closed naming the value",
          (result.returncode, result.stderr[:160]))
    result, out = plot(["--width", "1000", "--plot-margin", "10", "--plot-margin", "999"], "c_last")
    check(result.returncode == 2 and "--plot-margin" in result.stderr and not out.exists(),
          "C6 a later invalid value still fails closed (last one wins, validated)",
          (result.returncode, result.stderr[:160]))


# ── D: doctor / help / docs ───────────────────────────────────────────────────
def doctor_json(binary):
    result = run(["doctor", "--json"], bin_path=binary)
    assert result.returncode == 0, result.stderr[-400:]
    return json.loads(result.stdout)


def family_d():
    result = run(["doctor"], bin_path=BIN)
    check(result.returncode == 0 and "57 pass, 0 fail, 1 skip" in result.stdout,
          "D1 doctor: 57 pass / 0 fail / 1 skip", result.stdout[-160:])
    new = doctor_json(BIN)
    base = doctor_json(PIN_BIN)
    check(new["summary"] == {"pass": 57, "fail": 0, "skip": 1}
          and base["summary"] == {"pass": 57, "fail": 0, "skip": 1},
          "D2 doctor summary on new and base: 57/0/1", (new["summary"], base["summary"]))
    nf = {f["id"]: f for f in new["fixtures"]}
    bf = {f["id"]: f for f in base["fixtures"]}
    verdict_same = all(nf[k]["status"] == bf[k]["status"] and nf[k]["step"] == bf[k]["step"]
                       and nf[k]["warning_codes"] == bf[k]["warning_codes"]
                       and nf[k]["problems"] == bf[k]["problems"]
                       and nf[k]["why"] == bf[k]["why"] for k in nf)
    check(verdict_same, "D3 every fixture verdict/step/codes/problems identical to base")
    differing = set()
    for k in nf:
        for key in nf[k]:
            if nf[k][key] != bf[k].get(key):
                differing.add(key)
    check(differing <= {"ms", "svg_bytes", "png_bytes", "ink_pixels"},
          "D4 only ms/bytes/ink_pixels differ vs base", differing)
    # R72 recalibration: R70 proved the natural canvas by SVG byte shrink vs
    # the pre-R70 base. R72 adds readable indentation and the three
    # `svg_grid-*` wrapper groups, so output bytes are no longer a size oracle.
    # Natural size is proven semantically by D7 (viewBox == tagged size) and
    # D7b; here we only require the formatting growth to be present on the
    # composed fixtures (base was a smaller minified SVG).
    # R73 P3-4: compare against the pre-R72 binary (R72 added indentation +
    # wrapper groups; 57/58 composed fixtures grow, the failed mathtext fixture
    # has no svg). Against the older pre-R70 binary one fixture shrinks (56),
    # so the 57 assertion has teeth.
    base72 = doctor_json(BASE72_BIN)
    b72 = {f["id"]: f for f in base72["fixtures"]}
    grown = sum(1 for k in nf if "svg_bytes" in nf[k] and "svg_bytes" in b72.get(k, {})
                and nf[k]["svg_bytes"] > b72[k]["svg_bytes"])
    check(grown == 57,
          "D5 calibrated to R72: pretty-printed/wrapped SVG bytes grow on 57 "
          "composed fixtures vs pre-R72 base (natural size proven by D7 viewBox)", grown)
    inkdiff = [(k, nf[k]["ink_pixels"], bf[k]["ink_pixels"]) for k in nf
               if nf[k].get("ink_pixels") != bf[k].get("ink_pixels")]
    check(len(inkdiff) == 5 and all(abs(a - b) <= 14 for _, a, b in inkdiff),
          "D6 ink pixel drift bounded (5 fixtures, <=14 px, no verdict change)",
          inkdiff)
    keep = TMP / "keep"
    result = run(["doctor", "--only", "ggplot2/bars_dodged", "--keep", str(keep),
                  "--json"], bin_path=BIN)
    svg_file = keep / "ggplot2_bars_dodged.svg"
    tagged = keep / "ggplot2_bars_dodged.tagged.svg"
    svg = svg_file.read_text() if svg_file.exists() else ""
    root = svg_root(svg) if svg else None
    troot = svg_root(tagged.read_text()) if tagged.exists() else None
    def size_value(text):
        return float(str(text).replace("pt", "").strip())
    check(result.returncode == 0 and root is not None and troot is not None
          and abs(size_value(root.get("width")) - size_value(troot.get("width"))) < 1e-6
          and abs(size_value(root.get("height")) - size_value(troot.get("height"))) < 1e-6,
          "D7 doctor stage 2 composes at the natural size (viewBox == tagged size, "
          "--plot-margin 0 keeps s=1)",
          (root.get("width") if root is not None else None,
           root.get("height") if root is not None else None,
           troot.get("width") if troot is not None else None,
           troot.get("height") if troot is not None else None))
    # the only cell group on the composed canvas spans the whole viewBox (margin 0)
    cell_ok = False
    if root is not None and troot is not None:
        for node in root.iter():
            if node.tag.endswith("g") and node.get("data-svg-grid-cell") == "0":
                for inner in node.iter():
                    if inner.tag.endswith("g") and inner.get("data-scale") == "xy" \
                            and not inner.get("transform"):
                        cell_ok = True
    check(cell_ok and root is not None and root.get("viewBox") == "0 0 216 144",
          "D7b zero-margin cell has no translation and viewBox 0 0 216 144 (natural)",
          root.get("viewBox") if root is not None else None)
    help_text = run(["--help"]).stdout
    check("percentages of the canvas axis; default" in help_text
          and "1.2%" in help_text and "top,right,bottom,left" in help_text
          and "bare --plot-margin (no value) means the default" in help_text
          and "outer margins; default 24" not in help_text,
          "D8 --help documents percentage semantics + default 1.2 + bare flag")
    cli_doc = (ROOT / "ARCHITECTURE/cli.md").read_text(encoding="utf-8")
    layout_doc = (ROOT / "ARCHITECTURE/layout.md").read_text(encoding="utf-8")
    check("画布百分比" in cli_doc and "1.2" in cli_doc and "百分比" in layout_doc
          and "默认 margin = 24" not in layout_doc and "默认 24" not in layout_doc,
          "D9 ARCHITECTURE/cli.md + layout.md state percentage semantics, no old 24")
    guide = (ROOT / "docs/general-figure-guide/references/02a_svg_grid_assembly.md").read_text(encoding="utf-8")
    check("1.2" in guide and "默认 24" not in guide and "24 时" not in guide,
          "D10 guide 02a updated (default 1.2%, no default 24)")


# ── T: teeth against pinned pre-fix binary ────────────────────────────────────
def family_t():
    base_plan = plan(["--width", "1200"], bin_path=PIN_BIN)
    check(canvas_of(base_plan) != (1200.0, 960.0) and first_cell(base_plan) == (1152.0, 921.6),
          "T1 base default is 24 pt (canvas 1200x969.6, cell 1152x921.6) — "
          "A1 default assertion is red on base",
          (canvas_of(base_plan), first_cell(base_plan)))
    base_abs = plan(["--width", "1000", "--height", "800", "--plot-margin", "10,20,30,40"],
                    bin_path=PIN_BIN)
    check(first_cell(base_abs) == (940.0, 760.0),
          "T2 base treats --plot-margin as absolute pt (cell 940x760 = left40,right20,"
          "top10,bottom30) — A5 red on base",
          (canvas_of(base_abs), first_cell(base_abs)))
    r, o = plot(["--width", "1200", "--plot-margin"], "t3", bin_path=PIN_BIN)
    check(r.returncode != 0 and "missing value" in r.stderr and not o.exists(),
          "T3 base rejects bare --plot-margin with missing value — A9/A10 red on base",
          (r.returncode, r.stderr[:120]))
    r, o = plot(["--width", "1000", "--plot-margin", "100"], "t4", bin_path=PIN_BIN)
    check(r.returncode == 0 and o.exists()
          and "left + right" not in r.stderr,
          "T4 base treats 10,20,30,40 / 100 as absolute pt and succeeds (no "
          "percent fail-closed) — C1/C5 red on base",
          (r.returncode, r.stderr[:160]))
    r, o = plot(["--width", "1000", "--plot-margin", "1.2%"], "t5", bin_path=PIN_BIN)
    check(r.returncode != 0 and "must be a number" in r.stderr and "'%' sign" not in r.stderr,
          "T5 base says `must be a number` for 1.2% (not percent-aware) — C2 red on base",
          r.stderr[:160])
    keepdir = TMP / "t_keep"
    run(["doctor", "--only", "ggplot2/bars_dodged", "--keep", str(keepdir), "--json"],
        bin_path=PIN_BIN)
    bsvg = keepdir / "ggplot2_bars_dodged.svg"
    btag = keepdir / "ggplot2_bars_dodged.tagged.svg"
    check(bsvg.exists() and btag.exists()
          and svg_root(bsvg.read_text()).get("width") != svg_root(btag.read_text()).get("width"),
          "T6 base doctor composes on natural+48 canvas (viewBox != tagged width) — "
          "D7 red on base", bsvg.exists())
    new = doctor_json(BIN)
    base = doctor_json(PIN_BIN)
    check(any(n["svg_bytes"] != b["svg_bytes"] for n, b in
              zip(new["fixtures"], base["fixtures"]))
          and is_new_doctor(BIN) and not is_new_doctor(PIN_BIN),
          "T7 base doctor JSON differs (48-pt canvas/bytes) and lacks R70 zero-margin "
          "compose — base is pinned pre-fix")


def is_new_doctor(binary):
    keep = TMP / ("nd_" + binary.name.replace("/", "_"))
    result = run(["doctor", "--only", "ggplot2/bars_dodged", "--keep", str(keep),
                  "--json"], bin_path=binary)
    svg = keep / "ggplot2_bars_dodged.svg"
    tag = keep / "ggplot2_bars_dodged.tagged.svg"
    def size_value(text):
        return float(str(text).replace("pt", "").strip())
    return (result.returncode == 0 and svg.exists() and tag.exists()
            and abs(size_value(svg_root(svg.read_text()).get("width"))
                    - size_value(svg_root(tag.read_text()).get("width"))) < 1e-6)


def main():
    for path, label in ((BIN, "SVG_GRID_BIN"), (PIN_BIN, "pre-fix binary"),
                        (RENDER, "reference renderer")):
        if not path.is_file():
            print("missing %s: %s" % (label, path), file=sys.stderr)
            return 2
    print("BIN=%s\nVIS=%s\nPIN=%s\nRENDER=%s\n" % (BIN, VIS_BIN, PIN_BIN, RENDER))
    family_a()
    family_b()
    family_c()
    family_d()
    family_t()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 0 if not FAILED else 1


if __name__ == "__main__":
    sys.exit(main())
