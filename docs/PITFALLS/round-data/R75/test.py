#!/usr/bin/env python3
"""R75 evidence — R74 review P2-1 (symbol without viewBox under position),
P2-2 (verbatim definition body W7 scan), and P3 close-out.

Families
  A  P2-1: a `<symbol>` **without** a valid `viewBox` is drawn in the
     instance's user space. Under `position` its own `font-size="12"` and its
     child `<text>` (own 12, inherited, or inside `<g font-size="12">`) all
     become 24, matching the d1render/cairosvg oracle (source scaled by
     `transform="scale(2)"`); `xy` 24, `none` 12; a viewBox symbol stays 12
     under position/none/xy. The R74 expectations (`R74/test.py` A family,
     `tests_r74.rs`) pinned the wrong 12 and are corrected.
     Four-column table (修前 r74_before / 修后 new, d1render + cairosvg) is
     printed at the end of the run.
  B  P2-2: verbatim definition bodies (viewBox pattern, objectBoundingBox
     mask/clipPath, marker `markerUnits="strokeWidth"`, verbatim symbol,
     user-space body under position/none) scan child `<text>/<tspan>`
     non-finite `font-size`/`textLength` (attr and inline style) and report
     W7 with the values kept verbatim; rc 0, output bytes identical to the
     pre-R75 binary, pixels identical; finite values stay silent.
  C  P3: `domains::definition_body_is_verbatim` direct unit tests run and
     pass (5 tests); `ARCHITECTURE/layout.md`, `tag-protocol.md`,
     `warnings.md` carry the R74/R75 wording; `R74/meta.toml` has the R75
     amendments; R74/test.py C6 stays a string-match check (documented in
     R75 meta note).
  D  counts/docs/sizes: cargo test 558 lib + 79 bins + 282 selftest = 919
     (only increased); R19 snapshot 919/558/79/282; src and docs <= 20000 B;
     guide mirror diff empty; no tautological assertions.
  T  teeth: pinned pre-R75 binary `/tmp/r74_before_bin/svg_grid` (fallback
     `/tmp/r73_pin_bin/svg_grid`) keeps symbol no-viewBox own font-size 12
     under position (d1render xor 127/255, cairosvg 184/255), and is silent
     on verbatim-body W7 (pat_vb / mask_obb / clip_obb).
"""
import os, re, struct, subprocess, sys, tempfile, zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN_DEFAULT = "/tmp/r74_before_bin/svg_grid"
if not Path(PIN_DEFAULT).is_file():
    PIN_DEFAULT = "/tmp/r73_pin_bin/svg_grid"
PIN = Path(os.environ.get("SVG_GRID_PIN_BIN", PIN_DEFAULT))
RENDER = Path("/tmp/d1_eval/render/target/release/d1render")
CAIRO_PY = Path.home() / ".venv/bin/python"
FONT = ROOT / "fontlib"
TMP = Path(tempfile.mkdtemp(prefix="r75-evidence-"))
PASSED, FAILED = [], []
RENV = dict(os.environ, D1_FONT_DIR=str(FONT))
# four-column rows: (case, d1 before xor/ink, d1 after xor/ink, cairo after xor/ink)
FOUR = []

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
    r = subprocess.run([str(CAIRO_PY), "-c",
                        "import cairosvg,sys; cairosvg.svg2png(url=sys.argv[1], write_to=sys.argv[2], scale=1.0)",
                        str(s), str(p)], capture_output=True, text=True)
    return p if r.returncode == 0 and p.exists() else None

def src_svg(body):
    # source panel 100x80; the composer doubles it to 200x160 under position/xy.
    return ('<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">\n'
            '<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>\n'
            '%s\n</svg>\n' % body)

def oracle_svg(body):
    # d1render/cairosvg oracle for scale 2: the same source painted on a 2x
    # canvas with transform="scale(2)".
    return ('<svg width="200" height="160" viewBox="0 0 200 160" xmlns="http://www.w3.org/2000/svg">\n'
            '<rect x="0" y="0" width="200" height="160" fill="#FFFFFF" stroke="none"/>\n'
            '%s\n</svg>\n' % body)

def plot(binary, args):
    return subprocess.run([str(binary), "plot-grid"] + [str(a) for a in args],
                          capture_output=True, text=True)

def compose_text(binary, body, name):
    src = TMP / (name + "-src.svg"); out = TMP / (name + "-out.svg")
    src.write_text(src_svg(body))
    r = plot(binary, ["--input", src, "--output", out, "--width", "200", "--height", "160",
                      "--ncol", "1", "--plot-margin", "0"])
    return r, (out.read_text() if r.returncode == 0 and out.exists() else None)

def tags(svg, tag="text"): return re.findall(r"<%s\b[^>]*>" % tag, svg)
def attr(tag, name):
    m = re.search(r'\b%s="([^"]*)"' % re.escape(name), tag)
    return m.group(1) if m else None

def pixels(svg_text, name):
    """(d1_path, cairo_path) for an SVG text, or (None, None)."""
    return render(svg_text, name), cairo_render(svg_text, name)

# ── A: P2-1 symbol without viewBox under position ───────────────────────────
def family_a():
    # (case name, symbol open, child, symbol-own want position/xy/none)
    child_cases = [
        ("inherited", '<symbol id="s" font-size="12">',
         '<text x="10" y="40" fill="#000" font-family="Arial">A</text>'),
        ("own", '<symbol id="s" font-size="12">',
         '<text x="10" y="40" fill="#000" font-family="Arial" font-size="12">A</text>'),
        ("nested_g", '<symbol id="s" font-size="12">',
         '<g font-size="12"><text x="10" y="40" fill="#000" font-family="Arial">A</text></g>'),
    ]
    for case, sym_open, child in child_cases:
        for policy, want in (("position", "24"), ("xy", "24"), ("none", "12")):
            body = ('<defs>%s%s</symbol></defs>'
                    '<g data-scale="%s"><use href="#s" x="0" y="0"/></g>'
                    % (sym_open, child, policy))
            name = "a-%s-%s" % (case, policy)
            r, svg = compose_text(BIN, body, name)
            sym = tags(svg, "symbol")[0] if svg and tags(svg, "symbol") else ""
            text = tags(svg, "text")[0] if svg and tags(svg, "text") else ""
            gs = [t for t in (tags(svg, "g") if svg else []) if "font-size=" in t]
            got_sym = attr(sym, "font-size")
            ok = (r.returncode == 0 and got_sym == want
                  and text is not None and (case != "own" or attr(text, "font-size") == want)
                  and (case != "inherited" or attr(text, "font-size") is None)
                  and (case != "nested_g" or (gs and attr(gs[0], "font-size") == want)))
            check(ok, "A/%s symbol no-viewBox own/child follow %s (%s)" % (case, policy, want),
                  (r.returncode, got_sym, text, r.stderr[:100]))

    # viewBox symbol keeps 12 under every policy (no regression from A).
    for policy in ("position", "none", "xy"):
        body = ('<defs><symbol id="s" viewBox="0 0 10 10" font-size="12">'
                '<text x="1" y="8" fill="#000" font-family="Arial">A</text></symbol></defs>'
                '<g data-scale="%s"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>'
                % policy)
        r, svg = compose_text(BIN, body, "a-symvb-" + policy)
        sym = tags(svg, "symbol")[0] if svg and tags(svg, "symbol") else ""
        check(r.returncode == 0 and attr(sym, "font-size") == "12",
              "A/viewBox symbol stays 12 under %s" % policy, attr(sym, "font-size"))

    # Four-column pixels: inherited / own / nested_g under position.
    # Oracle: source with transform="scale(2)" on the panel group, rendered at 1x.
    for case, sym_open, child in child_cases:
        body = ('<defs>%s%s</symbol></defs>'
                '<g data-scale="position"><use href="#s" x="0" y="0"/></g>' % (sym_open, child))
        obody = ('<defs>%s%s</symbol></defs>'
                 '<g transform="scale(2)"><g><use href="#s" x="0" y="0"/></g></g>' % (sym_open, child))
        r_new, svg_new = compose_text(BIN, body, "a4-%s-new" % case)
        r_pin, svg_pin = compose_text(PIN, body, "a4-%s-pin" % case)
        pn, cn = pixels(svg_new, "a4-%s-n" % case) if svg_new else (None, None)
        pp, cp = pixels(svg_pin, "a4-%s-p" % case) if svg_pin else (None, None)
        po, co = pixels(oracle_svg(obody), "a4-%s-o" % case)
        dn = xor(gray(pn)[2], gray(po)[2]) if pn and po else None
        dp = xor(gray(pp)[2], gray(po)[2]) if pp and po else None
        dc = xor(gray(cn)[2], gray(co)[2]) if cn and co else None
        dcp = xor(gray(cp)[2], gray(co)[2]) if cp and co else None
        FOUR.append((case,
                     "d1 %s pin=%s ink=%s" % ("0/0" if dp == (0, 0) else str(dp), dp, ink(gray(pp)[2]) if pp else None),
                     "d1 new=%s ink=%s" % (dn, ink(gray(pn)[2]) if pn else None),
                     "cairo new=%s ink=%s" % (dc, ink(gray(cn)[2]) if cn else None),
                     "cairo pin=%s ink=%s" % (dcp, ink(gray(cp)[2]) if cp else None)))
        check(r_new.returncode == 0 and r_pin.returncode == 0 and dn == (0, 0) and dc == (0, 0),
              "A/oracle %s position d1render+cairosvg match scale(2) oracle 0/0" % case,
              (r_new.returncode, dn, dc))

    # R74 expectations corrected: no-viewBox symbol position is 24.
    r74 = (ROOT / "docs/PITFALLS/round-data/R74/test.py").read_text()
    tr74 = (ROOT / "src/transform/tests_r74.rs").read_text()
    check("tag == \"symbol\" and not verbatim" in r74 and "want = \"24\"" in r74,
          "A/R74/test.py A family expects symbol no-viewBox position 24")
    check('tag: "symbol"' in tr74 and 'position: "24"' in tr74,
          "A/tests_r74.rs Case carries position 24 for no-viewBox symbol")

# ── B: P2-2 verbatim definition body W7 scan ─────────────────────────────────
def family_b():
    defs_cases = [
        ("pat_vb", "xy",
         '<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10">'
         '<text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
         '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>'),
        ("mask_obb", "position",
         '<defs><mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1">'
         '<text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
         '</mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>'),
        ("clip_obb", "position",
         '<defs><clipPath id="c" clipPathUnits="objectBoundingBox">'
         '<text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
         '</clipPath></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" clip-path="url(#c)"/></g>'),
        ("pat_us_pos", "position",
         '<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30">'
         '<text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
         '</pattern></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>'),
    ]
    for case, policy, body in defs_cases:
        r_new, svg_new = compose_text(BIN, body, "b-%s-new" % case)
        r_pin, svg_pin = compose_text(PIN, body, "b-%s-pin" % case)
        stderr = r_new.stderr
        want_warn = ('<text font-size> "nan"' in stderr and '<text textLength> "inf"' in stderr
                     and "could not be rewritten, kept verbatim" in stderr)
        check(r_new.returncode == 0 and want_warn,
              "B/%s %s verbatim/user-space child text nan/inf reports W7" % (case, policy), stderr[:160])
        text = tags(svg_new, "text")[0] if svg_new and tags(svg_new, "text") else ""
        check(attr(text, "font-size") == "nan" and attr(text, "textLength") == "inf",
              "B/%s values kept verbatim (nan/inf)" % case, text)
        check(svg_new is not None and svg_new == svg_pin,
              "B/%s output bytes identical to pre-R75 binary" % case,
              (None if svg_new else "", None if svg_pin else ""))
        # render parity: pixels identical before/after (warning does not change output)
        pn = render(svg_new, "b-%s-n" % case) if svg_new else None
        pp = render(svg_pin, "b-%s-p" % case) if svg_pin else None
        d = xor(gray(pn)[2], gray(pp)[2]) if pn and pp else None
        check(pn is not None and pp is not None and d == (0, 0),
              "B/%s d1render pixels identical new vs pre-R75 (0/0)" % case, d)
        if case in ("pat_vb", "mask_obb"):
            FOUR.append((case,
                         "d1 pin-stderr=%s" % ("silent" if not r_pin.stderr.strip() else "warn"),
                         "d1 new-stderr=%s" % ("warn" if want_warn else "silent"),
                         "d1 new-vs-pin xor=%s" % (d,),
                         "bytes same=%s" % (svg_new == svg_pin)))

    # inline style token nan inside a verbatim body still warns, value kept.
    style_body = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10">'
                  '<text x="1" y="5" style="font-size: nan; fill: #000" font-family="Arial">A</text>'
                  '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>')
    r, svg = compose_text(BIN, style_body, "b-style-nan")
    check(r.returncode == 0 and 'style token "nan" kept verbatim: not finite' in r.stderr
          and svg is not None and 'style="font-size: nan; fill: #000"' in svg,
          "B/verbatim body inline style font-size nan warns W7, value kept",
          (r.returncode, r.stderr[:160]))

    # finite control: no warning, value 12 untouched.
    fin_body = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10">'
                '<text x="1" y="5" font-size="12" font-family="Arial">A</text>'
                '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>')
    r, svg = compose_text(BIN, fin_body, "b-finite")
    text = tags(svg, "text")[0] if svg and tags(svg, "text") else ""
    check(r.returncode == 0 and r.stderr.strip() == "" and attr(text, "font-size") == "12",
          "B/finite verbatim body child font-size 12 silent and untouched",
          (r.returncode, r.stderr[:120], text))

    # viewBox symbol child text nan: both pre-R75 and new report (parity, no teeth).
    sym_body = ('<defs><symbol id="s" viewBox="0 0 10 10"><text x="1" y="8" font-size="nan" font-family="Arial">A</text>'
                '</symbol></defs><g data-scale="xy"><use href="#s" x="10" y="10" width="40" height="40" fill="#000"/></g>')
    r_new, _ = compose_text(BIN, sym_body, "b-symvb-new")
    r_pin, _ = compose_text(PIN, sym_body, "b-symvb-pin")
    check(r_new.returncode == 0 and 'non-finite number "nan"' in r_new.stderr
          and r_pin.returncode == 0 and 'non-finite number "nan"' in r_pin.stderr,
          "B/viewBox symbol child text nan reports W7 (new and pre-R75 parity)",
          (r_new.stderr[:100], r_pin.stderr[:100]))

    wm = (ROOT / "ARCHITECTURE/warnings.md").read_text()
    check("verbatim 定义体" in wm and "R75" in wm,
          "B/warnings.md W7 line records verbatim definition-body scan (R75)")

# ── C: P3 direct unit tests / docs / amendments ──────────────────────────────
def family_c():
    tests = [
        "definition_body_is_verbatim_viewbox_pattern_and_symbol_and_marker_units",
        "definition_body_is_verbatim_obb_mask_and_clip_path_only",
        "definition_body_is_verbatim_gradient_default_and_filter_are_not",
        "definition_body_is_verbatim_invalid_view_box_falls_back_to_user_space",
        "definition_body_is_verbatim_user_space_pattern_and_marker_are_not",
    ]
    listed = subprocess.run(["cargo", "test", "--offline", "--lib", "--", "--list"], cwd=ROOT,
                            capture_output=True, text=True)
    missing = [t for t in tests if ("transform::domains::tests::%s: test" % t) not in listed.stdout]
    check(not missing, "C1 domains.rs has 5 direct definition_body_is_verbatim unit tests", missing)
    ran = subprocess.run(["cargo", "test", "--offline", "--lib", "--", "definition_body_is_verbatim"],
                         cwd=ROOT, capture_output=True, text=True)
    check(ran.returncode == 0 and all(("test transform::domains::tests::%s ... ok" % t) in ran.stdout for t in tests),
          "C2 the 5 definition_body_is_verbatim unit tests run and pass", ran.stdout[-300:])

    layout = (ROOT / "ARCHITECTURE/layout.md").read_text()
    check("7 标签" in layout and "mask/clipPath/pattern/marker/filter/linearGradient/radialGradient" in layout
          and "symbol" in layout and "verbatim 定义体" in layout and "R74" in layout and "R75" in layout,
          "C3 layout.md §4 syncs R74 7 tags + symbol, verbatim 12, user-space body_policy")
    tagp = (ROOT / "ARCHITECTURE/tag-protocol.md").read_text()
    check("非法值" in tagp and "strokeWidth" in tagp and "symbol" in tagp and "无 `viewBox`" in tagp,
          "C4 tag-protocol.md records markerUnits invalid fallback and no-viewBox symbol")
    r74meta = (ROOT / "docs/PITFALLS/round-data/R74/meta.toml").read_text()
    check("R75 追加更正" in r74meta and "R75 追加说明" in r74meta,
          "C5 R74/meta.toml carries both R75 amendments (symbol position 24; R19 R18 nested env red)")
    r75meta_path = ROOT / "docs/PITFALLS/round-data/R75/meta.toml"
    check(r75meta_path.is_file() and 'id = "R75"' in r75meta_path.read_text(),
          "C6 R75/meta.toml present")
    r74 = (ROOT / "docs/PITFALLS/round-data/R74/test.py").read_text()
    check("C6 R73 evidence has no stale four-tag" in r74,
          "C7 R74/test.py C6 string match kept (documented in R75 meta note; no real parse)")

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
          and '"unittests src/main.rs": 79' in r19 and '"tests/selftest/main.rs": 282' in r19
          and "R75 加 10 条" in r19,
          "D2 R19 snapshot updated to 919/558/79/282 with R75 note")
    big = [(str(p.relative_to(ROOT)), p.stat().st_size) for p in (ROOT / "src").rglob("*.rs") if p.stat().st_size > 20000]
    check(not big, "D3 all src/*.rs <= 20000 B", big)
    docs = [(rel, (ROOT / rel).stat().st_size) for rel in
            ("ARCHITECTURE/tag-protocol.md", "ARCHITECTURE/layout.md", "ARCHITECTURE/warnings.md",
             "docs/general-figure-guide/SKILL.md", "docs/general-figure-guide/references/02a_svg_grid_assembly.md")]
    check(all(s <= 20000 for _, s in docs), "D4 docs <= 20000 B", docs)
    guide = ROOT / "docs/general-figure-guide"; mirror = ROOT.parent / "manuscripts_skills/general-figure-guide"
    r = subprocess.run(["diff", "-rq", str(guide), str(mirror)], capture_output=True, text=True)
    check(r.returncode == 0 and r.stdout.strip() == "", "D5 guide canonical/mirror diff -rq empty", r.stdout[:200])
    src = (ROOT / "docs/PITFALLS/round-data/R75/test.py").read_text()
    bad_or = "or " + "True"
    bad_self = "lines[0] == " + "lines[0]"
    check(bad_or not in src and bad_self not in src
          and not re.search(r"for\s+[^\n]*:\s*\n\s*pass", src),
          "D6 R75 evidence has no tautological or-True/self-comparison assertions")

# ── T: teeth against pinned pre-R75 binary ───────────────────────────────────
def family_t():
    check(PIN.is_file(), "T0 pinned pre-R75 binary present", str(PIN))
    # T1: pin keeps no-viewBox symbol own font-size 12 under position (A red on pin).
    body = ('<defs><symbol id="s" font-size="12">'
            '<text x="10" y="40" fill="#000" font-family="Arial">A</text></symbol></defs>'
            '<g data-scale="position"><use href="#s" x="0" y="0"/></g>')
    r_pin, svg_pin = compose_text(PIN, body, "t1-pin")
    sym = tags(svg_pin, "symbol")[0] if svg_pin and tags(svg_pin, "symbol") else ""
    check(r_pin.returncode == 0 and attr(sym, "font-size") == "12",
          "T1 teeth: pin leaves no-viewBox symbol own font-size 12 under position (A red on pin)",
          attr(sym, "font-size"))
    # T2: pin d1render differs from the scale(2) oracle on symbol position.
    obody = ('<defs><symbol id="s" font-size="12">'
             '<text x="10" y="40" fill="#000" font-family="Arial">A</text></symbol></defs>'
             '<g transform="scale(2)"><g><use href="#s" x="0" y="0"/></g></g>')
    po = render(oracle_svg(obody), "t2-oracle")
    pp = render(svg_pin, "t2-pin") if svg_pin else None
    d = xor(gray(pp)[2], gray(po)[2]) if pp and po else None
    check(d is not None and d == (127, 255),
          "T2 teeth: pin symbol-position d1render differs from oracle 127/255 (A oracle red on pin)", d)
    # T3..T5: pin is silent on verbatim-body W7 (B red on pin).
    for case, want in (("pat_vb", "xy"), ("mask_obb", "position"), ("clip_obb", "position")):
        if case == "pat_vb":
            body = ('<defs><pattern id="p" patternUnits="userSpaceOnUse" width="30" height="30" viewBox="0 0 10 10">'
                    '<text x="1" y="5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
                    '</pattern></defs><g data-scale="xy"><rect x="0" y="0" width="100" height="80" fill="url(#p)"/></g>')
        elif case == "mask_obb":
            body = ('<defs><mask id="m" maskContentUnits="objectBoundingBox" x="0" y="0" width="1" height="1">'
                    '<text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
                    '</mask></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" mask="url(#m)"/></g>')
        else:
            body = ('<defs><clipPath id="c" clipPathUnits="objectBoundingBox">'
                    '<text x="0.1" y="0.5" font-size="nan" textLength="inf" font-family="Arial">A</text>'
                    '</clipPath></defs><g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#369" clip-path="url(#c)"/></g>')
        r_pin, _ = compose_text(PIN, body, "t-%s-pin" % case)
        check(r_pin.returncode == 0 and r_pin.stderr.strip() == "",
              "T3 teeth: pin is silent on %s verbatim-body W7 (B red on pin)" % case, r_pin.stderr[:120])

def print_four():
    print("\n== four-column table (d1render / cairosvg; before = %s) ==" % PIN)
    for row in FOUR:
        print("  %-12s | %s | %s | %s | %s" % row)

def main():
    if not BIN.is_file():
        print("FAIL missing binary:", BIN); return 2
    if not PIN.is_file():
        print("FAIL missing pin binary:", PIN); return 2
    if not RENDER.is_file():
        print("FAIL missing renderer:", RENDER); return 2
    probe = subprocess.run([str(CAIRO_PY), "-c", "import cairosvg"], capture_output=True, text=True)
    if probe.returncode != 0:
        print("FAIL missing cairosvg interpreter:", CAIRO_PY); return 2
    for fam in (family_a, family_b, family_c, family_d, family_t):
        print("\n== %s ==" % fam.__name__)
        fam()
    print_four()
    print("\nTOTAL: %d passed, %d failed (tmp %s)" % (len(PASSED), len(FAILED), TMP))
    return 0 if not FAILED else 1

if __name__ == "__main__":
    sys.exit(main())
