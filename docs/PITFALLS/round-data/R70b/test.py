#!/usr/bin/env python3
"""R70b evidence — R70 adversarial-review closure (fail-closed empty segments,
value naming, corrected numbers/docs, installer legacy registration).

Families
  A  `--plot-margin` rejects any empty comma segment fail-closed: `1,2,,3,4`,
     `,1,2,3,4`, `1,2,3,4,`, whitespace-only segments (`1,2, ,3,4`, `1,2,   ,3,4`)
     and `1,,2` all exit 2 with one English sentence naming the flag, the raw
     value (`got "..."`) and `run \\`svg_grid --help\\` for usage`, and write no
     output; empty string / whitespace-only string keep the "at least one
     number" rule (now with the value); valid 1/4-value calls still succeed.
  B  every `--plot-margin` usage error names the offending value: negative
     tokens (`-1`, `-0.5`, `-1.2`, `-1,2,3,4` -> `-1`, `1,-2,3,4` -> `-2`),
     wrong counts (`1,2`, `1,2,3`, `1,2,3,4,5`), `%` suffix (`1.2%`, `-1.2%`),
     non-number (`10,foo,20,30`), `inf`/`nan`, empty string. Negative list
     tokens reach margin validation instead of `unknown flag`/`missing value`;
     `-x` is still an unknown flag.
  C  legacy list flags are unchanged: `--label-x/--label-y/--hjust/--vjust`
     and `--rel-widths` still accept `1,,2` (same plan as the pre-R70b base
     binary with `--plot-margin 0`), empty strings still fail with "at least
     one number", `--rel-heights 1,,2` still fails the same way.
  D  corrected docs/tests/numbers: R19 BASELINE 869 + lib 524/main 79; R57/R64b/R67
     updated (869/524/79); layout_tests R70 has 4 tests (not 10); R70/meta.toml
     carries the corrected fixture numbers (canvas 600x400, cell 585.6x390.4,
     s 2.711) and the R70b correction note; R69/meta.toml no longer promises
     "待 R70 修正"; ARCHITECTURE/install.md is honest (frontmatter structure,
     ASCII trim, no UTF-8 check; difference registered as R69 P1-2); R70
     evidence has no C2 exemption; changed source/doc/R70b scripts <= 20000 B.
  E  installer unreadable-style guard (R70b) and R69 suite: both
     `tests/test-install.sh` (62 checks) and `tests/test-install-release.sh`
     (80 checks) pass; an unreadable style file yields structured `FAIL: ...
     unreadable`/`fix:` and no raw `awk:` error.
  T  teeth against the pinned base binary `/tmp/r70_before_bin` (f4a8181):
     base silently accepts multi-comma lists (rc=0, output written), omits the
     value on negative/count errors, and says `missing value` for negative
     list/percent tokens — so A/B are red on base.

Run: python3 docs/PITFALLS/round-data/R70b/test.py
     SVG_GRID_PIN_BIN=/tmp/r70_before_bin python3 docs/PITFALLS/round-data/R70b/test.py  # red (A/B)
     SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R70b/test.py                     # rc=2
Exit: 0 all green, 1 at least one check red, 2 missing binary or pinned artifact.
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r70_before_bin"))
VIS_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", str(BIN)))
TMP = Path(tempfile.mkdtemp(prefix="r70b-evidence-"))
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
    return subprocess.run([str(bin_path or VIS_BIN)] + [str(a) for a in args],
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
    return result


# ── A: empty comma segments fail closed ──────────────────────────────────────
def family_a():
    for value in ["1,2,,3,4", ",1,2,3,4", "1,2,3,4,", "1,2, ,3,4",
                  "1,2,   ,3,4", "1,,2"]:
        result, out = plot(["--width", "1000", "--plot-margin", value], "a_" + str(len(value)))
        err = result.stderr
        check(result.returncode == 2 and "--plot-margin" in err
              and "empty value" in err
              and ('got "%s"' % value) in err
              and "run `svg_grid --help` for usage" in err
              and err.strip().count("\n") == 0 and not out.exists(),
              "A1 empty segment %r: rc=2, one sentence names flag+value, no output" % value,
              (result.returncode, err[:200], out.exists()))
    for value in ["", " ", "   "]:
        result, out = plot(["--width", "1000", "--plot-margin", value], "a_ws")
        err = result.stderr
        check(result.returncode == 2 and "--plot-margin" in err
              and "at least one number" in err
              and ('got "%s"' % value) in err
              and "run `svg_grid --help` for usage" in err and not out.exists(),
              "A2 empty/whitespace-only %r keeps rule and names value" % value,
              (result.returncode, err[:200]))
    result = plan(["--width", "1000", "--height", "800", "--plot-margin", "10,20,30,40"])
    check(result.returncode == 0 and "cell 400x480" in result.stdout,
          "A3 valid four-value percent still succeeds (cell 400x480)", result.stdout[:160])
    result = plan(["--width", "1000", "--plot-margin", "60,50,0,0"])
    check(result.returncode == 0 and result.stderr == "",
          "A4 60+50 on different axes remains valid", result.stderr[:160])
    result = plan(["--width", "1000", "--plot-margin", "1,2,3,4,"])
    check(result.returncode == 2 and "--plot-margin" in result.stderr,
          "A5 trailing comma is rejected (not silently truncated)", result.stderr[:160])


# ── B: usage errors name the offending value ─────────────────────────────────
def family_b():
    cases = [
        ("-1", "non-negative", 'got "-1"'),
        ("-0.5", "non-negative", 'got "-0.5"'),
        ("-1.2", "non-negative", 'got "-1.2"'),
        ("1,2", "one percentage or four", 'got "1,2"'),
        ("1,2,3", "one percentage or four", 'got "1,2,3"'),
        ("1,2,3,4,5", "one percentage or four", 'got "1,2,3,4,5"'),
        ("-1,2,3,4", "non-negative", 'got "-1"'),
        ("1,-2,3,4", "non-negative", 'got "-2"'),
        ("-1.2%", "without a '%' sign", 'got "-1.2%"'),
        ("1.2%", "without a '%' sign", 'got "1.2%"'),
        ("10,foo,20,30", 'must be a number, got "foo"', 'got "foo"'),
        ("inf", "finite", 'got "inf"'),
        ("nan", "finite", 'got "nan"'),
        ("", "at least one number", 'got ""'),
    ]
    for value, needle, shown in cases:
        result, out = plot(["--width", "1000", "--plot-margin", value], "b_usage")
        err = result.stderr
        check(result.returncode == 2 and "--plot-margin" in err and needle in err
              and shown in err and "run `svg_grid --help` for usage" in err
              and "unknown flag" not in err and "missing value" not in err
              and not out.exists(),
              "B1 usage %r: rc=2, names flag+value (%s), no output" % (value, shown),
              (result.returncode, err[:200]))
    result, out = plot(["--width", "1000", "--plot-margin", "1,-2,3,4"], "b_tok")
    check(result.returncode == 2 and 'got "-2"' in result.stderr and '"-1"' not in result.stderr,
          "B2 negative token inside a four-value list is named (-2, not -1)", result.stderr[:160])
    result, out = plot(["--width", "1000", "--plot-margin", "-x"], "b_x")
    check(result.returncode == 2 and 'unknown flag "-x"' in result.stderr and not out.exists(),
          "B3 unknown -x still reports unknown flag (not a margin token)", result.stderr[:160])
    result = plan(["--width", "1000", "--plot-margin", "--plot-margin", "2"])
    check(result.returncode == 0 and "canvas 1000x" in result.stdout,
          "B4 bare --plot-margin followed by --plot-margin 2 still works", result.stderr[:160])


# ── C: legacy flags keep old lenient behavior ────────────────────────────────
def family_c():
    cases = [
        ["--labels", "A,B", "--label-x", "1,,2"],
        ["--labels", "A,B", "--label-y", "0,,1"],
        ["--labels", "A,B", "--hjust", "0,,1"],
        ["--labels", "A,B", "--vjust", "1,"],
        ["--ncol", "2", "--rel-widths", "1,,2"],
    ]
    for extra in cases:
        args = ["--width", "1000", "--plot-margin", "0"] + extra
        new = plan(args)
        old = plan(args, bin_path=PIN_BIN)
        check(new.returncode == 0 and old.returncode == 0 and new.stdout == old.stdout
              and new.stderr == old.stderr,
              "C1 legacy %s still accepted, plan byte-equal to base" % " ".join(extra),
              (new.returncode, old.returncode, new.stdout[:80], old.stdout[:80]))
    for flag in ["--label-x", "--label-y", "--hjust", "--vjust"]:
        result = plan(["--width", "1000", "--plot-margin", "0", "--labels", "A,B",
                       flag, ""])
        check(result.returncode == 2 and flag in result.stderr
              and "at least one number" in result.stderr,
              "C2 %s empty string still fails with the old rule" % flag,
              (result.returncode, result.stderr[:160]))
    args = ["--width", "1000", "--ncol", "1", "--nrow", "2", "--plot-margin", "0",
            "--rel-heights", "1,,2"]
    new = plan(args)
    old = plan(args, bin_path=PIN_BIN)
    check(new.returncode == 2 and old.returncode == 2
          and new.stderr == old.stderr and new.stdout == old.stdout,
          "C3 --rel-heights 1,,2 keeps base fail-closed behavior",
          (new.returncode, old.returncode, new.stderr[:160]))
    result, out = plot(["--width", "1000", "--plot-margin", "1,,2"], "c_tight")
    check(result.returncode == 2 and "empty value" in result.stderr,
          "C4 only --plot-margin rejects empty segments (legacy flags still lenient)",
          result.stderr[:160])


# ── D: corrected numbers, test counts, docs honesty ──────────────────────────
def read(rel):
    return (ROOT / rel).read_text(encoding="utf-8")


def family_d():
    r19 = read("docs/PITFALLS/round-data/R19/test.py")
    check(re.search(r"^BASELINE = 919\b", r19, re.M) is not None
          and '"unittests src/lib.rs": 558' in r19
          and '"unittests src/main.rs": 79' in r19
          and '"tests/selftest/main.rs": 282' in r19
          and "R70b 加 2 条" in r19 and "+ 4 条 layout" in r19
          and "R71 加 13 条" in r19 and "R73 加 9 条" in r19 and "R74 加 6 条" in r19 and "R75 加 10 条" in r19,
          "D1 R19 snapshot is 919 = 558 + 79 + 282 with R71/R73/R74/R75 notes")
    r57 = read("docs/PITFALLS/round-data/R57/test.py")
    r64b = read("docs/PITFALLS/round-data/R64b/test.py")
    r67 = read("docs/PITFALLS/round-data/R67/test.py")
    check("919 = 558 + 79 + 282" in r57 and "== baseline == 919" in r57
          and '"unittests src/lib.rs": 558' in r64b
          and "PASS  919 `#[test]`" in r67,
          "D2 R57/R64b/R67 count snapshots updated to 919/558/79/282")
    layout = read("src/layout_tests.rs")
    r70_tests = [
        "percent_margins_scale_with_each_canvas_axis",
        "explicit_four_value_percent_margins_use_their_own_axis",
        "auto_label_band_unions_with_the_percent_top_and_resolves_height",
        "percent_margins_fail_closed_when_no_area_is_left",
    ]
    check(all(("fn " + name) in layout for name in r70_tests)
          and layout.count("#[test]") >= 4,
          "D3 layout_tests carries the four R70 percent-margin tests")
    r70meta = read("docs/PITFALLS/round-data/R70/meta.toml")
    check("600×416→600×400" in r70meta and "552×368→585.6×390.4" in r70meta
          and "2.556→2.711" in r70meta
          and "552×441.6/518.4×403.2/5.52 有误" in r70meta
          and "+10 layout" not in r70meta and "cell 552×441.6→518.4×403.2" not in r70meta
          and "856/511/79/266" in r70meta and "28/70" in r70meta,
          "D4 R70 meta has corrected fixture numbers, +4 layout, 856 counts, old-evidence note")
    r69meta = read("docs/PITFALLS/round-data/R69/meta.toml")
    check("待 R70 修正" not in r69meta and "R70 未修" in r69meta
          and "R70b 仅做文档如实" in r69meta and "登记为遗留" in r69meta,
          "D5 R69 meta no longer promises a R70 fix; registers the remnant honestly")
    install_md = read("ARCHITECTURE/install.md")
    check("ASCII 空白 trim" in install_md and "不做 UTF-8 校验" in install_md
          and "R69 评审 P1-2" in install_md and "检查 UTF-8 可读" not in install_md,
          "D6 ARCHITECTURE/install.md is honest (ASCII trim, no UTF-8 check; R69 P1-2)")
    cli_md = read("ARCHITECTURE/cli.md")
    check("UTF-8" in cli_md and "非法 UTF-8" in cli_md,
          "D7 ARCHITECTURE/cli.md keeps the authoritative UTF-8 frontmatter contract")
    r70test = read("docs/PITFALLS/round-data/R70/test.py")
    check('value in ("-1", "1,2")' not in r70test
          and '("1,2,,3,4", "empty value"' in r70test
          and '("-1,2,3,4", "non-negative"' in r70test,
          "D8 R70 evidence C2 has no value exemption and covers multi-comma/negative lists")
    limits = [
        "src/cli/parse.rs", "src/cli/args_helpers.rs", "src/cli/margin_tests.rs",
        "install.sh", "scripts/install-from-source.sh", "ARCHITECTURE/install.md",
        "docs/PITFALLS/round-data/R70b/test.py",
    ]
    sizes = [(p, (ROOT / p).stat().st_size) for p in limits]
    check(all(size <= 20000 for _, size in sizes),
          "D9 changed source/docs/R70b evidence <= 20000 B", sizes)


# ── E: installer unreadable-style guard / R69 suites ────────────────────────
def family_e():
    for script, expected in [("tests/test-install.sh", "62 passed, 0 failed"),
                             ("tests/test-install-release.sh", "80 passed, 0 failed")]:
        result = subprocess.run(["bash", str(ROOT / script)], cwd=ROOT,
                                capture_output=True, text=True)
        check(result.returncode == 0 and expected in result.stdout,
              "E1 %s: rc=0 (%s)" % (script, expected),
              (result.returncode, result.stdout[-160:], result.stderr[-160:]))
    result = subprocess.run(["bash", str(ROOT / "tests/test-install.sh")], cwd=ROOT,
                            capture_output=True, text=True)
    check("unreadable" in result.stdout and "no raw awk error" in result.stdout,
          "E2 install-from-source --check reports unreadable style structurally, no raw awk")
    result = subprocess.run(["bash", str(ROOT / "tests/test-install-release.sh")], cwd=ROOT,
                            capture_output=True, text=True)
    check("unreadable" in result.stdout and "no raw awk error" in result.stdout,
          "E3 install.sh --check reports unreadable style structurally, no raw awk")
    home = TMP / "e4home"
    (home / "svg_grid/style/assembly").mkdir(parents=True, exist_ok=True)
    (home / "svg_grid/style/draw").mkdir(parents=True, exist_ok=True)
    for kind in ("assembly", "draw"):
        src = ROOT / ("docs/plot-style-examples/style1/default-%s.md" % kind)
        (home / ("svg_grid/style/%s/default.md" % kind)).write_bytes(src.read_bytes())
    prefix = TMP / "e4prefix"
    prefix.mkdir(exist_ok=True)
    (prefix / "svg_grid").write_bytes(BIN.read_bytes())
    (prefix / "svg_grid").chmod(0o755)
    env = dict(os.environ, HOME=str(home))
    env.pop("USERPROFILE", None)
    result = subprocess.run(
        ["bash", str(ROOT / "scripts/install-from-source.sh"), "--check",
         "--prefix", str(prefix), "--no-fixtures", "--no-fonts"],
        cwd=ROOT, capture_output=True, text=True, env=env)
    check(result.returncode == 0 and "OK: styles" in result.stdout,
          "E4 default styles pass install-from-source --check (R69 contract)",
          (result.returncode, result.stdout[-200:], result.stderr[-200:]))


# ── T: teeth against the pinned pre-fix base binary ──────────────────────────
def family_t():
    for value in ["1,2,,3,4", ",1,2,3,4", "1,2,3,4,", "1,2, ,3,4"]:
        result, out = plot(["--width", "1000", "--plot-margin", value], "t_multi",
                           bin_path=PIN_BIN)
        check(result.returncode == 0 and out.exists(),
              "T1 base silently accepts multi-comma %r (rc=0) — A1 red on base" % value,
              (result.returncode, result.stderr[:120], out.exists()))
    result, out = plot(["--width", "1000", "--plot-margin", "-1"], "t_neg", bin_path=PIN_BIN)
    check(result.returncode == 2 and "non-negative" in result.stderr
          and 'got "-1"' not in result.stderr,
          "T2 base negative error omits the value (-1) — B1 red on base",
          result.stderr[:160])
    result, out = plot(["--width", "1000", "--plot-margin", "1,2"], "t_count", bin_path=PIN_BIN)
    check(result.returncode == 2 and "one number or four" in result.stderr
          and 'got "1,2"' not in result.stderr,
          "T3 base count error omits the value (1,2) — B1 red on base",
          result.stderr[:160])
    result, out = plot(["--width", "1000", "--plot-margin", "-1,2,3,4"], "t_list", bin_path=PIN_BIN)
    check(result.returncode == 2 and "missing value" in result.stderr
          and "non-negative" not in result.stderr,
          "T4 base says missing value for -1,2,3,4 — B1/B2/B3 red on base",
          result.stderr[:160])
    result, out = plot(["--width", "1000", "--plot-margin", "1,-2,3,4"], "t_list2", bin_path=PIN_BIN)
    check(result.returncode == 2 and "non-negative" in result.stderr
          and 'got "-2"' not in result.stderr,
          "T5 base negative-list error omits the offending token — B1 red on base",
          result.stderr[:160])
    result, out = plot(["--width", "1000", "--plot-margin", "-1.2%"], "t_pct", bin_path=PIN_BIN)
    check(result.returncode == 2 and "missing value" in result.stderr,
          "T6 base says missing value for -1.2% — B1 red on base",
          result.stderr[:160])


def main():
    for path, label in ((BIN, "SVG_GRID_BIN"), (PIN_BIN, "pre-fix binary")):
        if not path.is_file():
            print("missing %s: %s" % (label, path), file=sys.stderr)
            return 2
    print("BIN=%s\nVIS=%s\nPIN=%s\n" % (BIN, VIS_BIN, PIN_BIN))
    family_a()
    family_b()
    family_c()
    family_d()
    family_e()
    family_t()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 0 if not FAILED else 1


if __name__ == "__main__":
    sys.exit(main())
