#!/usr/bin/env python3
"""R68 evidence — products never emit the hidden `<rect data-panel-box="main">`;
legacy panel-box inputs stay compatible and are stripped; the auto-convert
criterion no longer depends on the panel box; panel geometry falls back to the
canvas box (`viewBox` first, else root width/height).

Families
  A  convert products: raw svglite/untagged input -> rc=0, no data-panel-box,
     single root `<g data-scale="xy">`; legacy panel-box+data-scale input ->
     rc=0, box stripped from the output; re-running on the stripped output is
     already-converted and byte-identical; `--force` output equals non-force.
  B  plot-grid products: raw bare SVG (no panel box, no data-scale) and legacy
     panel-box input -> rc=0, no data-panel-box, white background kept,
     geometry equals the pre-R68 geometry (canvas box fallback; legacy box and
     canvas agree); composed product has no panel box, re-composing it is not
     auto-converted and does not double-scale inner geometry.
  C  fail-closed: a stray `data-scale` without a complete product shape (two
     root groups, no panel box), a legacy box without data-scale (half product),
     and two legacy boxes are rc=1 with clear wording and no output without
     `--force`; `--force` rebuilds and strips the box; `--check` is consistent.
  D  geometry audit of the tracked corpus: every tracked SVG that still carries
     a legacy panel box has its root box identical to the root canvas box
     (viewBox, else width/height); no tracked file emits data-scale without the
     panel box/cell wrappers; count tracked tests corpus 231.
  T  teeth: with SVG_GRID_PIN_BIN=/tmp/r68_before_bin the pre-fix product emits
     the hidden panel box in every family, so family A/B/C must go red; T itself
     records that the pre-fix binary differs and leaves the pre-fix evidence.

Run: python3 docs/PITFALLS/round-data/R68/test.py
     SVG_GRID_PIN_BIN=/tmp/r68_before_bin python3 docs/PITFALLS/round-data/R68/test.py  # must be red
     SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R68/test.py                   # rc=2, no silent skip
Exit: 0 all green, 1 at least one check red, 2 missing binary.
"""
import os
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r68_before_bin"))
VIS = Path(os.environ.get("SVG_GRID_PIN_BIN", str(BIN)))
TMP = Path(tempfile.mkdtemp(prefix="r68-evidence-"))
PASSED, FAILED = [], []

RAW = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" '
       'viewBox="0 0 100 80">\n<circle cx="50" cy="40" r="3" fill="#000000"/>\n'
       '<text x="10" y="20" font-size="10">Hi</text>\n</svg>\n')
LEGACY = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" '
          'viewBox="0 0 100 80">\n<rect data-panel-box="main" x="0" y="0" '
          'width="100" height="80" visibility="hidden" pointer-events="none"/>\n'
          '<g data-scale="position"><circle cx="50" cy="40" r="3" '
          'fill="#000000"/></g>\n</svg>\n')
STRAY = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" '
         'viewBox="0 0 100 80">\n<g data-scale="xy"><rect x="0" y="0" width="10" '
         'height="10"/></g>\n<g data-scale="xy"><rect x="20" y="0" width="10" '
         'height="10"/></g>\n</svg>\n')
HALF = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" '
        'viewBox="0 0 100 80">\n<rect data-panel-box="main" x="0" y="0" '
        'width="100" height="80" fill="none" stroke="none"/>\n'
        '<circle cx="50" cy="40" r="3" fill="#000000"/>\n</svg>\n')
TWO_BOXES = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" '
             'viewBox="0 0 100 80">\n<rect data-panel-box="main" x="0" y="0" '
             'width="100" height="80" fill="none" stroke="none"/>\n'
             '<rect data-panel-box="main" x="0" y="0" width="100" height="80" '
             'fill="none" stroke="none"/>\n<g data-scale="xy"><rect x="10" y="10" '
             'width="40" height="30" fill="#3366cc"/></g>\n</svg>\n')


def write(name, text):
    path = TMP / name
    path.write_text(text, encoding="utf-8")
    return path


def run(binary, args, output=None):
    # In-place runs (output == input) must keep the input file: the tool itself
    # reports "already converted; --output is the same file, nothing written".
    if output is not None and output.exists():
        inputs = [Path(str(a)).resolve() for i, a in enumerate(args)
                  if i > 0 and str(args[i - 1]) == "--input"]
        if output.resolve() not in inputs:
            output.unlink()
    proc = subprocess.run([str(binary)] + [str(a) for a in args],
                          capture_output=True)
    data = output.read_bytes() if output is not None and output.exists() else None
    return proc.returncode, data, proc.stdout, proc.stderr


def check(ok, label, detail=""):
    (PASSED if ok else FAILED).append(label)
    print(("PASS " if ok else "FAIL ") + label
          + (("  [%s]" % (detail,)) if detail and not ok else ""))
    return ok


def root_box_matches_canvas(rel):
    s = (ROOT / rel).read_text(errors="ignore")
    root = ET.fromstring(s)
    a = root.attrib
    vb = (a.get("viewBox") or "").replace(",", " ").split()
    if len(vb) == 4:
        cx, cy, cw, ch = map(float, vb)
    else:
        def num(v):
            v = (v or "").strip()
            return float(v[:-2] if v.endswith("px") else v)
        cx, cy, cw, ch = 0.0, 0.0, num(a.get("width")), num(a.get("height"))
    box = None
    for e in root:
        if isinstance(e.tag, str) and e.tag.split("}")[-1] == "rect" \
                and e.get("data-panel-box") == "main":
            box = e
            break
    if box is None:
        return False, "no root panel box"
    def n(v):
        v = (v or "0").strip()
        return float(v[:-2] if v.endswith("px") else v)
    return (abs(n(box.get("x")) - cx) < 1e-3 and abs(n(box.get("y")) - cy) < 1e-3
            and abs(n(box.get("width")) - cw) < 1e-3
            and abs(n(box.get("height")) - ch) < 1e-3), (box.get("x"), cx)


def family_a():
    raw = write("a-raw.svg", RAW)
    out = TMP / "a-raw.out.svg"
    rc, data, _, err = run(VIS, ["convert", "--input", raw, "--output", out], out)
    check(rc == 0 and data is not None, "A/raw convert rc=0", (rc, err[-120:]))
    text = data.decode() if data else ""
    check("data-panel-box" not in text and 'data-scale="xy"' in text,
          "A/raw convert product has no data-panel-box and keeps data-scale=xy",
          text[:200])
    once = TMP / "a-raw.once.svg"
    once.write_bytes(data or b"")
    rc2, data2, stdout2, _ = run(VIS, ["convert", "--input", once, "--output", once], once)
    check(rc2 == 0 and data2 == data and b"already converted" in stdout2,
          "A/converted product without panel box is idempotent (already converted, same bytes)",
          (rc2, stdout2[:120]))
    chk = run(VIS, ["convert", "--input", once, "--check"], None)
    check(chk[0] == 0 and b"already converted" in chk[2],
          "A/--check on product without panel box says already converted", (chk[0], chk[2][:120]))
    forced = TMP / "a-raw.force.svg"
    rc3, data3, _, _ = run(VIS, ["convert", "--input", raw, "--output", forced, "--force"], forced)
    check(rc3 == 0 and data3 == data, "A/--force output equals non-force output", rc3)

    legacy = write("a-legacy.svg", LEGACY)
    lout = TMP / "a-legacy.out.svg"
    rc4, ldata, lout_text, _ = run(VIS, ["convert", "--input", legacy, "--output", lout], lout)
    ltext = ldata.decode() if ldata else ""
    check(rc4 == 0 and "data-panel-box" not in ltext and ldata is not None,
          "A/legacy panel-box+data-scale input accepted and box stripped", (rc4, ltext[:160]))
    check(b"stripped the legacy panel box" in lout_text,
          "A/legacy convert says the legacy panel box was stripped", lout_text[:160])
    again = TMP / "a-legacy.again.svg"
    rc5, adata, aout, _ = run(VIS, ["convert", "--input", lout, "--output", again], again)
    check(rc5 == 0 and adata == ldata and b"already converted" in aout,
          "A/stripped legacy product re-run is already converted and byte-identical",
          (rc5, aout[:120]))


def family_b():
    raw = write("b-raw.svg", RAW)
    leg = write("b-legacy.svg", LEGACY)
    out_raw = TMP / "b-raw.out.svg"
    out_leg = TMP / "b-legacy.out.svg"
    args = ["--width", "200", "--height", "160", "--ncol", "1", "--plot-margin", "0"]
    rc1, d1, s1, e1 = run(VIS, ["plot-grid", "--input", raw, "--output", out_raw, "--verbose"] + args, out_raw)
    rc2, d2, s2, e2 = run(VIS, ["plot-grid", "--input", leg, "--output", out_leg, "--verbose"] + args, out_leg)
    t1 = d1.decode() if d1 else ""
    t2 = d2.decode() if d2 else ""
    check(rc1 == 0 and rc2 == 0 and d1 and d2, "B/bare and legacy plot-grid rc=0",
          (rc1, rc2, e1[-100:], e2[-100:]))
    check("data-panel-box" not in t1 and "data-panel-box" not in t2,
          "B/plot-grid products emit no data-panel-box", t1[:160] + " | " + t2[:160])
    check('<rect x="0" y="0" width="200" height="160" fill="#FFFFFF"' in t1,
          "B/white background rect is kept", t1[:200])
    check('data-svg-grid-cell="0"' in t1 and 'data-svg-grid-cell="0"' in t2,
          "B/cell wrapper is present", t1[:200])
    check('<circle cx="100" cy="80" r="3"' in t1 and '<circle cx="100" cy="80" r="3"' in t2,
          "B/canvas-box fallback scales bare SVG 2x (100,80); legacy box agrees", t1[:300])
    check(b"no conversion protocol marker" in e1 and b"auto-converted" in e1,
          "B/bare SVG was auto-converted in memory (no protocol marker)", e1[:200])
    check(b"auto-converted" not in e2,
          "B/legacy panel-box input is NOT auto-converted", e2[:200])
    # recompose the composed product (no panel box, 1 cell of same canvas)
    out_again = TMP / "b-again.out.svg"
    rc3, d3, _, e3 = run(VIS, ["plot-grid", "--input", out_leg, "--output", out_again, "--verbose"] + args, out_again)
    t3 = d3.decode() if d3 else ""
    check(rc3 == 0 and d3 and "data-panel-box" not in t3,
          "B/re-composed product rc=0 and no data-panel-box", (rc3, e3[-120:]))
    check(t3.count('data-svg-grid-cell="0"') == 2,
          "B/re-composed product nests one more cell wrapper (no auto-convert/double scale)",
          t3.count('data-svg-grid-cell="0"'))
    check('<g data-scale="position"><circle cx="100" cy="80" r="3"' in t3,
          "B/inner position geometry is not scaled twice", t3[:300])

    # recompose the legacy (**converted**, stripped) product too
    conv = TMP / "b-conv.svg"
    rc0, cdata, _, _ = run(VIS, ["convert", "--input", leg, "--output", conv], conv)
    check(rc0 == 0 and cdata and b"data-panel-box" not in cdata, "B/legacy convert product no box", rc0)
    out_c = TMP / "b-conv.out.svg"
    rc4, d4, _, e4 = run(VIS, ["plot-grid", "--input", conv, "--output", out_c] + args, out_c)
    t4 = d4.decode() if d4 else ""
    check(rc4 == 0 and d4 and "data-panel-box" not in t4 and '<circle cx="100" cy="80"' in t4,
          "B/re-composed stripped converted product scales once (100,80)", (rc4, t4[:200]))


def family_c():
    stray = write("c-stray.svg", STRAY)
    out = TMP / "c-stray.out.svg"
    rc, data, _, err = run(VIS, ["convert", "--input", stray, "--output", out], out)
    check(rc == 1 and data is None and b"force" in err,
          "C/stray data-scale incomplete product fails closed without --force",
          (rc, err[-160:]))
    chk = run(VIS, ["convert", "--input", stray, "--check"], None)
    check(chk[0] == 1 and b"force" in chk[3],
          "C/--check agrees on stray data-scale", chk[0])
    force_out = TMP / "c-stray.force.svg"
    fchk = run(VIS, ["convert", "--input", stray, "--check", "--force"], None)
    check(fchk[0] == 0 and b"compatible" in fchk[2],
          "C/--check --force agrees with write --force", fchk[0])
    rc_f, data_f, _, _ = run(VIS, ["convert", "--input", stray, "--output", force_out, "--force"], force_out)
    check(rc_f == 0 and data_f and b"data-panel-box" not in data_f,
          "C/--force rebuilds a bad half product without panel box", (rc_f, (data_f or b"")[:160]))

    half = write("c-half.svg", HALF)
    hout = TMP / "c-half.out.svg"
    rc_h, data_h, _, err_h = run(VIS, ["convert", "--input", half, "--output", hout], hout)
    check(rc_h == 1 and data_h is None and b"half-finished" in err_h and b"force" in err_h,
          "C/legacy box without data-scale is still a half-finished product",
          (rc_h, err_h[-160:]))
    rc_hf, data_hf, _, _ = run(VIS, ["convert", "--input", half, "--output", hout, "--force"], hout)
    check(rc_hf == 0 and data_hf and b"data-panel-box" not in data_hf,
          "C/legacy half product with --force completes and strips box", rc_hf)

    two = write("c-twobox.svg", TWO_BOXES)
    tout = TMP / "c-twobox.out.svg"
    rc_t, data_t, _, err_t = run(VIS, ["convert", "--input", two, "--output", tout], tout)
    check(rc_t == 1 and data_t is None and b"exactly one" in err_t and b"force" in err_t,
          "C/two legacy boxes fail closed naming exactly one", (rc_t, err_t[-160:]))


def family_d():
    listed = subprocess.run(["git", "-C", str(ROOT), "ls-files", "--", "tests"],
                            capture_output=True, text=True, check=True).stdout.splitlines()
    tracked = sorted(r for r in listed if r.endswith(".svg"))
    check(len(tracked) == 231, "D/231 tracked tests/**/*.svg", len(tracked))
    box_files = [r for r in tracked if "data-panel-box" in (ROOT / r).read_text(errors="ignore")]
    bad = [(r, why) for r in box_files for ok, why in [root_box_matches_canvas(r)] if not ok]
    check(len(box_files) == 108,
          "D/108 tracked files still carry a legacy panel box", len(box_files))
    check(not bad,
          "D/every legacy root panel box equals the root canvas box (viewBox first)", bad[:3])
    scale_bad = []
    for r in tracked:
        s = (ROOT / r).read_text(errors="ignore")
        if "data-scale" not in s:
            continue
        if "data-panel-box" in s or 'data-svg-grid-cell="' in s:
            continue
        try:
            root = ET.fromstring(s)
        except ET.ParseError:
            continue
        kids = [c for c in root if isinstance(c.tag, str)]
        if not (len(kids) == 1 and kids[0].tag.split("}")[-1] == "g"
                and kids[0].get("data-scale") == "xy"):
            scale_bad.append((r, [k.tag.split("}")[-1] for k in kids]))
    check(not scale_bad,
          "D/every tracked data-scale file without box/cell is the single-xy-g product",
          scale_bad[:3])
    raw = write("d-bare.svg", RAW)
    out = TMP / "d-bare.out.svg"
    rc, data, _, err = run(VIS, ["plot-grid", "--input", raw, "--output", out, "--verbose",
                                 "--width", "200", "--height", "160", "--ncol", "1",
                                 "--plot-margin", "0"], out)
    check(rc == 0 and data and b"data-panel-box" not in data and b"auto-converted" in err,
          "D/no-box/no-data-scale raw SVG still auto-converts", (rc, err[:120]))


def family_t():
    check(PIN.is_file(), "T/pre-fix binary exists: %s" % PIN, str(PIN))
    if not PIN.is_file():
        return
    raw = write("t-raw.svg", RAW)
    out = TMP / "t-raw.out.svg"
    rc, data, _, _ = run(PIN, ["convert", "--input", raw, "--output", out], out)
    check(rc == 0 and data and b"data-panel-box" in data,
          "T/pre-fix convert product still emits data-panel-box", rc)
    leg = write("t-legacy.svg", LEGACY)
    out2 = TMP / "t-legacy.out.svg"
    rc2, data2, _, _ = run(PIN, ["convert", "--input", leg, "--output", out2], out2)
    check(rc2 == 0 and data2 and b"data-panel-box" in data2,
          "T/pre-fix legacy convert copies the panel box into the output", rc2)
    out3 = TMP / "t-plot.out.svg"
    rc3, data3, _, _ = run(PIN, ["plot-grid", "--input", raw, "--output", out3,
                                 "--width", "200", "--height", "160", "--ncol", "1",
                                 "--plot-margin", "0"], out3)
    check(rc3 == 0 and data3 and b"data-panel-box" in data3,
          "T/pre-fix plot-grid product still emits data-panel-box", rc3)
    stray = write("t-stray.svg", STRAY)
    out4 = TMP / "t-stray.out.svg"
    rc4, data4, _, _ = run(PIN, ["convert", "--input", stray, "--output", out4], out4)
    check(rc4 == 0 and data4 and b"data-panel-box" in data4,
          "T/pre-fix accepts a stray data-scale product and inserts a box", rc4)


def main():
    for binary, label in ((BIN, "SVG_GRID_BIN"), (PIN, "pre-fix build")):
        if not binary.is_file():
            print("missing %s: %s" % (label, binary), file=sys.stderr)
            return 2
    print("BIN=%s\nVIS=%s\nPIN=%s\n" % (BIN, VIS, PIN))
    family_a()
    family_b()
    family_c()
    family_d()
    family_t()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 0 if not FAILED else 1


if __name__ == "__main__":
    sys.exit(main())
