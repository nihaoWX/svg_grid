#!/usr/bin/env python3
"""R69 evidence — `svg_grid style` subcommand + installers sync the two default styles.

Families
  A  style subcommand (run with $SVG_GRID_PIN_BIN when set): `--list-assembly-style` /
     `--list-draw-style` list `name — description` from `$HOME/svg_grid/style/<kind>/*.md`
     without bodies, sorted, live-read; `--view-*` prints the whole file byte for byte;
     malformed/missing frontmatter, invalid UTF-8 and uppercase `.MD` are handled
     fail-closed (rc=2, stderr file + problem + `Fix:`, compliant stdout rows kept);
     unknown name rc=2 names the available names; empty/missing dir rc=0; usage errors
     rc=2 with `--help`; help covers all four flags; unset HOME rc=3 (no cwd write).
  B  `scripts/install-from-source.sh`: syncs the two default styles into a fake HOME
     (`mkdir -p` + `cp -f`, idempotent, overwrites), `--no-styles` skips, `--dry-run`
     prints the plan and writes nothing, `--check` verifies both files read-only
     (missing/empty/malformed frontmatter => rc=2 + `Fix:`), `--help` lists --no-styles.
  C  network installers: `install.sh` downloads both raw main files into a temp dir,
     validates their frontmatter, then writes them through temp files (`$HOME/svg_grid/
     style/{assembly,draw}/default.md`); failed/malformed downloads preserve existing
     files and leave the prefix untouched; `--dry-run` makes zero network calls and
     writes nothing; `--check` checks styles read-only (rc=2 when missing/malformed);
     `install.ps1` carries the same static style contract.
  D  docs/default-style contract: the two tracked default files carry valid frontmatter
     and ARCHITECTURE/cli.md + ARCHITECTURE/install.md document the style contract.
  T  teeth: pinned pre-fix artifacts (`/tmp/r69_before_bin`, the pre-fix installers)
     still lack the style subcommand / style sync, and are red against the family A/B/C
     assertions when used through SVG_GRID_PIN_BIN / SVG_GRID_PIN_INSTALL_FROM_SOURCE /
     SVG_GRID_PIN_INSTALL_SH.

Run: python3 docs/PITFALLS/round-data/R69/test.py
     SVG_GRID_PIN_BIN=/tmp/r69_before_bin python3 docs/PITFALLS/round-data/R69/test.py  # red
     SVG_GRID_INSTALL_FROM_SOURCE=/tmp/r69_before_install-from-source.sh \
       python3 docs/PITFALLS/round-data/R69/test.py                                    # red
     SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R69/test.py                   # rc=2
Exit: 0 all green, 1 at least one check red, 2 missing binary or pinned artifact.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BIN = Path(os.environ.get("SVG_GRID_BIN", str(ROOT / "target/release/svg_grid")))
PIN_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", "/tmp/r69_before_bin"))
VIS_BIN = Path(os.environ.get("SVG_GRID_PIN_BIN", str(BIN)))
PIN_FROM_SOURCE = Path(os.environ.get(
    "SVG_GRID_PIN_INSTALL_FROM_SOURCE", "/tmp/r69_before_install-from-source.sh"))
PIN_INSTALL = Path(os.environ.get(
    "SVG_GRID_PIN_INSTALL_SH", "/tmp/r69_before_install.sh"))
PIN_PS1 = Path(os.environ.get("SVG_GRID_PIN_INSTALL_PS1", "/tmp/r69_before_install.ps1"))
FROM_SOURCE = Path(os.environ.get(
    "SVG_GRID_INSTALL_FROM_SOURCE", str(ROOT / "scripts/install-from-source.sh")))
INSTALL_SH = Path(os.environ.get("SVG_GRID_INSTALL_SH", str(ROOT / "install.sh")))
STYLE_DIR = ROOT / "docs/plot-style-examples/style1"
ASSEMBLY_SRC = STYLE_DIR / "default-assembly.md"
DRAW_SRC = STYLE_DIR / "default-draw.md"
TMP = Path(tempfile.mkdtemp(prefix="r69-evidence-"))
PASSED, FAILED = [], []

RAW_URL = "https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1"


def check(ok, label, detail=""):
    (PASSED if ok else FAILED).append(label)
    print(("PASS " if ok else "FAIL ") + label
          + (("  [%s]" % (detail,)) if detail and not ok else ""))
    return ok


def run(cmd, env=None, cwd=None):
    return subprocess.run([str(c) for c in cmd], capture_output=True, text=True,
                          env=env, cwd=cwd)


def temp_home(name):
    home = TMP / ("home-" + name)
    (home / "svg_grid/style/assembly").mkdir(parents=True, exist_ok=True)
    (home / "svg_grid/style/draw").mkdir(parents=True, exist_ok=True)
    return home


def style_env(home, drop_home=False):
    env = dict(os.environ)
    if drop_home:
        env.pop("HOME", None)
        env.pop("USERPROFILE", None)
    else:
        env["HOME"] = str(home)
        env.pop("USERPROFILE", None)
    return env


def family_a():
    home = temp_home("a")
    a_dst = home / "svg_grid/style/assembly/default.md"
    d_dst = home / "svg_grid/style/draw/default.md"
    shutil.copyfile(ASSEMBLY_SRC, a_dst)
    shutil.copyfile(DRAW_SRC, d_dst)

    out = run([VIS_BIN, "style", "--list-assembly-style"], style_env(home))
    check(out.returncode == 0 and "default — 默认组图风格" in out.stdout
          and out.stderr == "" and "# 画布比例" not in out.stdout,
          "A/list-assembly-style shows name — description and never the body",
          (out.returncode, out.stdout[:120], out.stderr[:120]))
    out = run([VIS_BIN, "style", "--list-draw-style"], style_env(home))
    check(out.returncode == 0 and "default — 默认调图/出图风格" in out.stdout
          and "# 单 Panel" not in out.stdout,
          "A/list-draw-style shows name — description and never the body",
          (out.returncode, out.stdout[:120], out.stderr[:120]))
    out = run([VIS_BIN, "style", "--view-assembly-style", "default"], style_env(home))
    check(out.returncode == 0 and out.stdout.encode("utf-8") == ASSEMBLY_SRC.read_bytes()
          and out.stderr == "",
          "A/view-assembly-style prints the whole file byte for byte",
          (out.returncode, len(out.stdout.encode("utf-8")), out.stderr[:120]))
    out = run([VIS_BIN, "style", "--view-draw-style", "default"], style_env(home))
    check(out.returncode == 0 and out.stdout.encode("utf-8") == DRAW_SRC.read_bytes(),
          "A/view-draw-style prints the whole file byte for byte",
          (out.returncode, len(out.stdout.encode("utf-8")), out.stderr[:120]))

    # Live read: new file plus a renamed description show up on the next call.
    (home / "svg_grid/style/assembly/extra.md").write_text(
        "---\nname: paper\ndescription: 论文风格\n---\nLIVE BODY\n", encoding="utf-8")
    d_dst.write_text("---\nname: default\ndescription: changed now\n---\nD2\n",
                     encoding="utf-8")
    out = run([VIS_BIN, "style", "--list-assembly-style"], style_env(home))
    check(out.returncode == 0 and "default — 默认组图风格" in out.stdout
          and "paper — 论文风格" in out.stdout and "LIVE BODY" not in out.stdout,
          "A/list reads the style directory live", out.stdout[:160])
    out = run([VIS_BIN, "style", "--list-draw-style"], style_env(home))
    check(out.returncode == 0 and "default — changed now" in out.stdout,
          "A/list reflects an edited description immediately", out.stdout[:160])

    # Sorting is stable by name; uppercase .MD and directories are ignored.
    (home / "svg_grid/style/assembly/zz.md").write_text(
        "---\nname: aaa\ndescription: first\n---\n", encoding="utf-8")
    (home / "svg_grid/style/assembly/UPPER.MD").write_text(
        "---\nname: upper\ndescription: ignored\n---\n", encoding="utf-8")
    (home / "svg_grid/style/assembly/sub.md").mkdir()
    out = run([VIS_BIN, "style", "--list-assembly-style"], style_env(home))
    lines = out.stdout.splitlines()
    check(out.returncode == 0 and len(lines) == 3 and lines[0].startswith("aaa — ")
          and lines[1].startswith("default — ") and lines[2].startswith("paper — "),
          "A/list sorts by name and ignores UPPER.MD and sub.md directories",
          (out.returncode, lines))
    (home / "svg_grid/style/assembly/UPPER.MD").unlink()
    os.rmdir(home / "svg_grid/style/assembly/sub.md")

    bad = home / "svg_grid/style/assembly/broken.md"
    bad.write_text("---\nname: broken\n---\nBODY MUST NOT LEAK\n", encoding="utf-8")
    out = run([VIS_BIN, "style", "--list-assembly-style"], style_env(home))
    check(out.returncode == 2 and str(bad) in out.stderr
          and "missing `description:`" in out.stderr and "Fix:" in out.stderr
          and "aaa — first" in out.stdout and "BODY MUST NOT LEAK" not in out.stdout,
          "A/list with a bad md is rc=2 fail-closed, names file+Fix:, keeps good rows",
          (out.returncode, out.stdout[:120], out.stderr[:200]))
    raw = home / "svg_grid/style/assembly/bytes.md"
    raw.write_bytes(b"\xff\xfe\x00bad")
    out = run([VIS_BIN, "style", "--list-assembly-style"], style_env(home))
    check(out.returncode == 2 and str(raw) in out.stderr
          and "not valid UTF-8" in out.stderr and "Fix:" in out.stderr,
          "A/invalid UTF-8 is a non-compliant md (rc=2, file + Fix:)",
          (out.returncode, out.stderr[:200]))
    out = run([VIS_BIN, "style", "--view-assembly-style", "broken"], style_env(home))
    check(out.returncode == 2 and str(bad) in out.stderr and "Fix:" in out.stderr
          and out.stdout == "",
          "A/view hitting a broken style is rc=2 naming file + Fix:",
          (out.returncode, out.stdout[:80], out.stderr[:200]))
    raw.unlink()
    bad.unlink()

    out = run([VIS_BIN, "style", "--view-assembly-style", "nope"], style_env(home))
    check(out.returncode == 2 and '"nope"' in out.stderr and "aaa" in out.stderr
          and "Fix:" in out.stderr and "--list-assembly-style" in out.stderr,
          "A/unknown view name is rc=2 naming the request and available names",
          (out.returncode, out.stderr[:200]))

    empty = temp_home("empty")
    for kind in ("assembly", "draw"):
        out = run([VIS_BIN, "style", "--list-%s-style" % kind], style_env(empty))
        check(out.returncode == 0 and out.stdout == "" and out.stderr == "",
              "A/empty %s directory lists nothing and exits 0" % kind,
              (out.returncode, out.stdout[:80], out.stderr[:120]))
    shutil.rmtree(empty / "svg_grid/style/draw")
    out = run([VIS_BIN, "style", "--list-draw-style"], style_env(empty))
    check(out.returncode == 0 and out.stdout == "",
          "A/missing style directory lists nothing and exits 0", out.returncode)

    for args in ([], ["--bogus"], ["--view-assembly-style"],
                 ["--list-assembly-style", "--list-draw-style"],
                 ["--view-draw-style", "default", "--list-draw-style"]):
        out = run([VIS_BIN, "style"] + args, style_env(home))
        check(out.returncode == 2 and "--help" in out.stderr,
              "A/bad usage %r is rc=2 and points at --help" % (args,),
              (out.returncode, out.stderr[:120]))

    out = run([VIS_BIN, "style", "--help"], style_env(home))
    check(out.returncode == 0 and all(flag in out.stdout for flag in (
        "--list-assembly-style", "--list-draw-style",
        "--view-assembly-style", "--view-draw-style")),
        "A/style --help covers all four flags", out.stdout[-200:])
    out = run([VIS_BIN, "--help"], style_env(home))
    check(out.returncode == 0 and "--list-assembly-style" in out.stdout
          and "--view-draw-style" in out.stdout,
          "A/global --help covers the style flags", out.stdout[-200:])

    cwd = TMP / "unset-home-cwd"
    cwd.mkdir()
    out = run([VIS_BIN, "style", "--list-draw-style"], style_env(home, drop_home=True), cwd=cwd)
    check(out.returncode == 3 and "HOME" in out.stderr and not (cwd / "svg_grid").exists(),
          "A/unset HOME is config rc=3 (no relative data root, no panic)",
          (out.returncode, out.stderr[:200]))


def fake_repo(name, script):
    fake = TMP / ("repo-" + name)
    (fake / "scripts").mkdir(parents=True)
    (fake / "target/release").mkdir(parents=True)
    (fake / "tests/fixtures").mkdir(parents=True)
    (fake / "fontlib").mkdir(parents=True)
    (fake / "docs/plot-style-examples/style1").mkdir(parents=True)
    dst = fake / "scripts/install-from-source.sh"
    shutil.copyfile(script, dst)
    os.chmod(dst, 0o755)
    shutil.copyfile(ASSEMBLY_SRC, fake / "docs/plot-style-examples/style1/default-assembly.md")
    shutil.copyfile(DRAW_SRC, fake / "docs/plot-style-examples/style1/default-draw.md")
    binary = fake / "target/release/svg_grid"
    binary.write_text("#!/usr/bin/env bash\nprintf 'svg_grid 0.1.0\\n'\n", encoding="utf-8")
    os.chmod(binary, 0o755)
    (fake / "tests/fixtures/one.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg"/>\n', encoding="utf-8")
    return fake, dst


def run_source_script(script, home, args, fake):
    env = dict(os.environ)
    env["HOME"] = str(home)
    # A cargo that fails proves --no-build / --check / --dry-run never build.
    fake_bin = TMP / ("bin-" + home.name)
    fake_bin.mkdir(exist_ok=True)
    cargo = fake_bin / "cargo"
    cargo.write_text("#!/usr/bin/env bash\nexit 99\n", encoding="utf-8")
    os.chmod(cargo, 0o755)
    env["PATH"] = str(fake_bin) + ":" + env.get("PATH", "")
    return run(["bash", script] + args, env, cwd=fake)


def family_b():
    fake, script = fake_repo("fromsource", FROM_SOURCE)
    home = TMP / "home-b"
    home.mkdir()
    prefix = TMP / "prefix-b"
    a_dst = home / "svg_grid/style/assembly/default.md"
    d_dst = home / "svg_grid/style/draw/default.md"

    out = run_source_script(script, home, ["--help"], fake)
    check(out.returncode == 0 and "--no-styles" in out.stdout
          and "default styles" in out.stdout and "skill" in out.stdout,
          "B/install-from-source --help lists --no-styles and default styles",
          (out.returncode, out.stdout[:200]))

    out = run_source_script(script, home, ["--bogus"], fake)
    check(out.returncode == 2 and "unknown argument --bogus" in out.stderr,
          "B/unknown flag is rc=2", (out.returncode, out.stderr[:120]))

    out = run_source_script(script, home, ["--no-build", "--no-fixtures", "--no-fonts",
                                           "--prefix", str(prefix)], fake)
    check(out.returncode == 0 and a_dst.is_file() and d_dst.is_file()
          and a_dst.read_bytes() == ASSEMBLY_SRC.read_bytes()
          and d_dst.read_bytes() == DRAW_SRC.read_bytes()
          and ("styles: default styles in %s/svg_grid/style" % home) in out.stdout,
          "B/install copies both default styles into the data root",
          (out.returncode, out.stdout[-200:], out.stderr[:160]))
    check(not (home / ".commandcode").exists() and not (home / ".dsh").exists()
          and "skill:" not in out.stdout,
          "B/install never installs the skill", out.stdout[-160:])

    if a_dst.is_file() and d_dst.is_file():
        a_dst.write_text("stale\n", encoding="utf-8")
        out = run_source_script(script, home, ["--no-build", "--no-fixtures", "--no-fonts",
                                               "--prefix", str(prefix)], fake)
        check(out.returncode == 0 and a_dst.read_bytes() == ASSEMBLY_SRC.read_bytes(),
              "B/re-run overwrites a modified default style", out.returncode)
    else:
        check(False, "B/re-run overwrites a modified default style",
              ("no default styles installed; skipping rewrite", out.returncode))

    out = run_source_script(script, home, ["--check", "--no-fixtures", "--no-fonts", "--prefix", str(prefix)], fake)
    check(out.returncode == 0 and "OK: styles" in out.stdout and "skill" not in out.stdout,
          "B/--check OK reports styles and no skill", (out.returncode, out.stdout[-160:]))

    if d_dst.is_file():
        d_dst.unlink()
    out = run_source_script(script, home, ["--check", "--no-fixtures", "--no-fonts", "--prefix", str(prefix)], fake)
    check(out.returncode == 2
          and ("FAIL: default draw style at %s is missing" % d_dst) in out.stdout
          and "fix:  bash" in out.stdout
          and "OK: styles" not in out.stdout,
          "B/--check missing draw style is rc=2 and names the file + fix",
          (out.returncode, out.stdout[-240:]))
    d_dst.write_text("no frontmatter\n", encoding="utf-8")
    out = run_source_script(script, home, ["--check", "--no-fixtures", "--no-fonts", "--prefix", str(prefix)], fake)
    check(out.returncode == 2 and "first line must be ---" in out.stdout,
          "B/--check malformed frontmatter is rc=2",
          (out.returncode, out.stdout[-200:]))
    d_dst.write_text("---\nname: default\ndescription:   \n---\nbody\n", encoding="utf-8")
    out = run_source_script(script, home, ["--check", "--no-fixtures", "--no-fonts", "--prefix", str(prefix)], fake)
    check(out.returncode == 2 and "empty description: field" in out.stdout,
          "B/--check empty description is rc=2", (out.returncode, out.stdout[-200:]))
    d_dst.write_text(DRAW_SRC.read_text(encoding="utf-8"), encoding="utf-8")

    out = run_source_script(script, home, ["--check", "--no-fixtures", "--no-fonts",
                                           "--prefix", str(prefix), "--no-styles"], fake)
    check(out.returncode == 0 and "note: styles    skipped (--no-styles)" in out.stdout,
          "B/--check --no-styles skips the style check",
          (out.returncode, out.stdout[-160:]))

    nostyle_home = TMP / "home-b-nostyle"
    nostyle_home.mkdir()
    nostyle_prefix = TMP / "prefix-b-nostyle"
    out = run_source_script(script, nostyle_home,
                            ["--no-build", "--no-fixtures", "--no-fonts", "--no-styles",
                             "--prefix", str(nostyle_prefix)], fake)
    check(out.returncode == 0 and "styles: skipped (--no-styles)" in out.stdout
          and not (nostyle_home / "svg_grid/style").exists(),
          "B/--no-styles skips the style step and writes no style directory",
          (out.returncode, out.stdout[-160:]))

    dry_home = TMP / "home-b-dry"
    dry_home.mkdir()
    dry_prefix = TMP / "prefix-b-dry"
    out = run_source_script(script, dry_home,
                            ["--dry-run", "--no-build", "--no-fixtures", "--no-fonts",
                             "--prefix", str(dry_prefix)], fake)
    check(out.returncode == 0
          and ("dry-run: would copy %s" % (fake / "docs/plot-style-examples/style1/default-assembly.md")) in out.stdout
          and ("-> %s/svg_grid/style/draw/default.md" % dry_home) in out.stdout
          and not (dry_home / "svg_grid").exists() and not dry_prefix.exists(),
          "B/--dry-run prints the style copy plan and writes nothing",
          (out.returncode, out.stdout[-240:]))


FAKE_CURL = r'''#!/usr/bin/env bash
url=""
head=0
for a in "$@"; do
  case "$a" in
    https://*) url="$a" ;;
    -fsSIL) head=1 ;;
  esac
done
[ -n "${FAKE_CURL_LOG:-}" ] && printf '%s\n' "$url" >> "$FAKE_CURL_LOG"
if [ "${FAKE_CURL_FAIL:-0}" = "1" ]; then
  printf 'curl: (22) fake network failure\n' >&2
  exit 22
fi
if [ "$head" -eq 1 ]; then
  printf 'https://github.com/nihaoWX/svg_grid/releases/tag/%s\n' "${FAKE_LATEST_TAG:-v0.1.0}"
  exit 0
fi
case "$url" in
  https://raw.githubusercontent.com/nihaoWX/svg_grid/main/*)
    if [ "${FAKE_FAIL_RAW:-0}" = "1" ]; then
      printf 'curl: (22) fake raw failure\n' >&2
      exit 22
    fi
    rel="/raw/${url#https://raw.githubusercontent.com/nihaoWX/svg_grid/main/}" ;;
  https://github.com/nihaoWX/svg_grid/*)
    rel="${url#https://github.com/nihaoWX/svg_grid}" ;;
  *)
    printf 'curl: (22) 404 %s\n' "$url" >&2
    exit 22 ;;
esac
[ -f "$FAKE_ROOT$rel" ] || { printf 'curl: (22) 404 %s\n' "$url" >&2; exit 22; }
cat "$FAKE_ROOT$rel"
'''


def fake_network(name="net"):
    fake = TMP / ("fake-" + name)
    bin_dir = TMP / "net-bin"
    bin_dir.mkdir(exist_ok=True)
    curl = bin_dir / "curl"
    curl.write_text(FAKE_CURL, encoding="utf-8")
    os.chmod(curl, 0o755)
    latest = fake / "releases/latest/download"
    latest.mkdir(parents=True)
    pkg = TMP / "pkg"
    pkg.mkdir(exist_ok=True)
    binary = pkg / "svg_grid"
    binary.write_text("#!/usr/bin/env bash\nprintf 'svg_grid 0.1.0\\n'\n", encoding="utf-8")
    os.chmod(binary, 0o755)
    asset = "svg_grid-x86_64-linux.tar.gz"
    subprocess.run(["tar", "-czf", str(latest / asset), "-C", str(pkg), "svg_grid"], check=True)
    sums = subprocess.run(["sha256sum", str(latest / asset)], capture_output=True,
                          text=True, check=True).stdout
    (latest / "SHA256SUMS").write_text(sums.replace(str(latest / asset), asset),
                                       encoding="utf-8")
    raw = fake / "raw/docs/plot-style-examples/style1"
    raw.mkdir(parents=True)
    shutil.copyfile(ASSEMBLY_SRC, raw / "default-assembly.md")
    shutil.copyfile(DRAW_SRC, raw / "default-draw.md")
    return fake, bin_dir, asset


def run_network(installer, root, home, args, bin_dir, extra=None):
    env = dict(os.environ)
    env.update({"PATH": str(bin_dir) + ":" + env.get("PATH", ""),
                "HOME": str(home), "FAKE_ROOT": str(root),
                "FAKE_CURL_LOG": str(TMP / "curl.log"),
                "FAKE_LATEST_TAG": "v0.1.0"})
    if extra:
        env.update(extra)
    (TMP / "curl.log").write_text("", encoding="utf-8")
    out = run(["bash", installer] + args, env)
    log = (TMP / "curl.log").read_text(encoding="utf-8")
    return out, log


def family_c():
    fake, bin_dir, _ = fake_network("c")
    home = TMP / "home-c"
    home.mkdir()
    prefix = TMP / "prefix-c"
    style_home = home / "svg_grid/style"
    a_dst = style_home / "assembly/default.md"
    d_dst = style_home / "draw/default.md"

    out = run_network(INSTALL_SH, fake, home, ["--help"], bin_dir)[0]
    check(out.returncode == 0 and "default style" in out.stdout
          and "does NOT" in out.stdout and "installs the binary ONLY" not in out.stdout
          and "installs the agent skill" not in out.stdout,
          "C/install.sh --help mentions default styles and what is not installed",
          (out.returncode, out.stdout[:240]))

    out, log = run_network(INSTALL_SH, fake, home, ["--prefix", str(prefix)], bin_dir)
    check(out.returncode == 0 and (prefix / "svg_grid").is_file()
          and a_dst.read_bytes() == (fake / "raw/docs/plot-style-examples/style1/default-assembly.md").read_bytes()
          and d_dst.read_bytes() == (fake / "raw/docs/plot-style-examples/style1/default-draw.md").read_bytes()
          and ("styles: %s and %s" % (a_dst, d_dst)) in out.stdout,
          "C/install.sh installs the binary and both default styles",
          (out.returncode, out.stdout[-200:], out.stderr[:160]))
    check((RAW_URL + "/default-assembly.md") in log and (RAW_URL + "/default-draw.md") in log,
          "C/install.sh downloads both styles from the main raw URLs", log[-300:])

    dry_prefix = TMP / "prefix-c-dry"
    dry_home = TMP / "home-c-dry"
    dry_home.mkdir()
    out, log = run_network(INSTALL_SH, fake, dry_home,
                           ["--prefix", str(dry_prefix), "--dry-run"], bin_dir)
    check(out.returncode == 0 and "dry-run: style" in out.stdout
          and (RAW_URL + "/default-assembly.md") in out.stdout
          and log == "" and not dry_prefix.exists() and not (dry_home / "svg_grid").exists(),
          "C/install.sh --dry-run prints the style plan, zero curl calls, writes nothing",
          (out.returncode, out.stdout[-240:], log[:120]))

    a_dst.write_text("existing assembly marker\n", encoding="utf-8")
    d_dst.write_text("existing draw marker\n", encoding="utf-8")
    fail_prefix = TMP / "prefix-c-fail"
    out, _ = run_network(INSTALL_SH, fake, home,
                         ["--prefix", str(fail_prefix)], bin_dir, {"FAKE_FAIL_RAW": "1"})
    check(out.returncode != 0 and "style download failed" in out.stderr
          and "Fix:" in out.stderr
          and a_dst.read_text(encoding="utf-8") == "existing assembly marker\n"
          and d_dst.read_text(encoding="utf-8") == "existing draw marker\n"
          and not fail_prefix.exists(),
          "C/failed style download fails with Fix: and preserves existing styles/prefix",
          (out.returncode, out.stderr[-200:]))

    bad = TMP / "fake-badstyle"
    shutil.copytree(fake, bad, dirs_exist_ok=True)
    (bad / "raw/docs/plot-style-examples/style1/default-draw.md").write_text(
        "not frontmatter\n", encoding="utf-8")
    bad_prefix = TMP / "prefix-c-badstyle"
    out, _ = run_network(INSTALL_SH, bad, home, ["--prefix", str(bad_prefix)], bin_dir)
    check(out.returncode != 0 and "style is first line must be ---" in out.stderr
          and "Fix:" in out.stderr
          and a_dst.read_text(encoding="utf-8") == "existing assembly marker\n"
          and d_dst.read_text(encoding="utf-8") == "existing draw marker\n"
          and not bad_prefix.exists(),
          "C/malformed downloaded style is rejected before any file is written",
          (out.returncode, out.stderr[-240:]))

    # Restore valid installed styles and refresh the installed binary for --check.
    shutil.copyfile(fake / "raw/docs/plot-style-examples/style1/default-assembly.md", a_dst)
    shutil.copyfile(fake / "raw/docs/plot-style-examples/style1/default-draw.md", d_dst)
    out, _ = run_network(INSTALL_SH, fake, home, ["--prefix", str(prefix), "--check"], bin_dir)
    check(out.returncode == 0 and "styles:    default styles present" in out.stdout
          and "status:    up to date" in out.stdout and "skill" not in out.stdout,
          "C/install.sh --check OK reports styles and no skill",
          (out.returncode, out.stdout[-240:]))
    d_dst.unlink()
    out, _ = run_network(INSTALL_SH, fake, home, ["--prefix", str(prefix), "--check"], bin_dir)
    check(out.returncode == 2
          and ("styles:    default draw style missing at %s" % d_dst) in out.stdout,
          "C/install.sh --check missing style is rc=2 and names the file",
          (out.returncode, out.stdout[-240:]))
    d_dst.write_text("bad\n", encoding="utf-8")
    out, _ = run_network(INSTALL_SH, fake, home, ["--prefix", str(prefix), "--check"], bin_dir)
    check(out.returncode == 2 and "first line must be ---" in out.stdout,
          "C/install.sh --check malformed style is rc=2", (out.returncode, out.stdout[-240:]))

    ps1 = (ROOT / "install.ps1").read_text(encoding="utf-8")
    check("default-assembly.md" in ps1 and "default-draw.md" in ps1
          and "raw.githubusercontent.com/$Repo/main" in ps1
          and "svg_grid\\style" in ps1 and "assembly\\default.md" in ps1
          and "draw\\default.md" in ps1,
          "C/install.ps1 references main raw style sources and Windows data-root targets")
    check("Get-StyleProblem" in ps1 and "Install-StyleFile" in ps1
          and "dry-run: style" in ps1 and "default styles only" in ps1
          and "installs the svg_grid binary only" not in ps1,
          "C/install.ps1 validates/stages styles, plans dry-run and notes styles only")


def family_d():
    check(ASSEMBLY_SRC.is_file() and DRAW_SRC.is_file(),
          "D/both tracked default style files exist")
    for path, desc in ((ASSEMBLY_SRC, "默认组图风格"), (DRAW_SRC, "默认调图/出图风格")):
        lines = path.read_text(encoding="utf-8").splitlines()
        check(len(lines) > 3 and lines[0] == "---" and lines[1] == "name: default"
              and lines[2] == "description: " + desc and lines[3] == "---",
              "D/%s frontmatter is name: default and its description" % path.name,
              lines[:4])
    cli = (ROOT / "ARCHITECTURE/cli.md").read_text(encoding="utf-8")
    check("--list-assembly-style" in cli and "--view-draw-style" in cli
          and "frontmatter" in cli and "退出 **2**" in cli and "退出 **3**" in cli,
          "D/ARCHITECTURE/cli.md documents the style contract, frontmatter and exit codes")
    inst = (ROOT / "ARCHITECTURE/install.md").read_text(encoding="utf-8")
    check("--no-styles" in inst and "default.md" in inst and "style/" in inst,
          "D/ARCHITECTURE/install.md documents styles, --no-styles and --check")


def family_t():
    for path, label in ((PIN_BIN, "pre-fix binary"), (PIN_FROM_SOURCE, "pre-fix install-from-source.sh"),
                        (PIN_INSTALL, "pre-fix install.sh"), (PIN_PS1, "pre-fix install.ps1")):
        check(path.is_file(), "T/%s exists: %s" % (label, path), str(path))
    check(VIS_BIN != BIN or not os.environ.get("SVG_GRID_PIN_BIN"),
          "T/VIS is the pinned binary when SVG_GRID_PIN_BIN is set")
    home = temp_home("t")
    shutil.copyfile(ASSEMBLY_SRC, home / "svg_grid/style/assembly/default.md")
    out = run([PIN_BIN, "style", "--list-assembly-style"], style_env(home))
    check(out.returncode == 2 and "unknown subcommand" in out.stderr
          and "default —" not in out.stdout,
          "T/pre-fix binary has no style subcommand (rc=2 unknown subcommand)",
          (out.returncode, out.stderr[:160]))
    out = run([PIN_BIN, "style", "--view-assembly-style", "default"], style_env(home))
    check(out.returncode == 2 and out.stdout == "",
          "T/pre-fix binary cannot view styles", (out.returncode, out.stdout[:80]))

    fake, old_script = fake_repo("oldfs", PIN_FROM_SOURCE)
    old_home = TMP / "home-t-oldfs"
    old_home.mkdir()
    out = run_source_script(old_script, old_home, ["--help"], fake)
    check(out.returncode == 0 and "--no-styles" not in out.stdout
          and "default style" not in out.stdout,
          "T/pre-fix install-from-source --help has no --no-styles/style step")
    out = run_source_script(old_script, old_home,
                            ["--no-build", "--no-fixtures", "--no-fonts",
                             "--prefix", str(TMP / "prefix-t-oldfs")], fake)
    check(out.returncode == 0 and not (old_home / "svg_grid/style").exists()
          and "styles:" not in out.stdout,
          "T/pre-fix install-from-source writes no default styles",
          (out.returncode, out.stdout[-160:]))

    fake_net, bin_dir, _ = fake_network("t")
    old_home_net = TMP / "home-t-oldnet"
    old_home_net.mkdir()
    out, log = run_network(PIN_INSTALL, fake_net, old_home_net, ["--help"], bin_dir)
    check(out.returncode == 0 and "binary ONLY" in out.stdout
          and "default style" not in out.stdout,
          "T/pre-fix install.sh --help still says binary ONLY")
    out, log = run_network(PIN_INSTALL, fake_net, old_home_net,
                           ["--prefix", str(TMP / "prefix-t-oldnet"), "--dry-run"], bin_dir)
    check(out.returncode == 0 and "style" not in out.stdout and log == "",
          "T/pre-fix install.sh --dry-run has no style plan",
          (out.returncode, out.stdout[:200]))
    old_ps1 = PIN_PS1.read_text(encoding="utf-8")
    check("default-assembly.md" not in old_ps1 and "Install-StyleFile" not in old_ps1
          and "installs the svg_grid binary only" in old_ps1,
          "T/pre-fix install.ps1 has no default style support")


def main():
    for path, label in ((BIN, "SVG_GRID_BIN"), (PIN_BIN, "pre-fix binary"),
                        (PIN_FROM_SOURCE, "pre-fix install-from-source.sh"),
                        (PIN_INSTALL, "pre-fix install.sh"),
                        (PIN_PS1, "pre-fix install.ps1")):
        if not path.is_file():
            print("missing %s: %s" % (label, path), file=sys.stderr)
            return 2
    print("BIN=%s\nVIS=%s\nPIN=%s\nFROM_SOURCE=%s\nINSTALL_SH=%s\n" % (
        BIN, VIS_BIN, PIN_BIN, FROM_SOURCE, INSTALL_SH))
    family_a()
    family_b()
    family_c()
    family_d()
    family_t()
    print("\n%d passed, %d failed" % (len(PASSED), len(FAILED)))
    return 0 if not FAILED else 1


if __name__ == "__main__":
    sys.exit(main())
