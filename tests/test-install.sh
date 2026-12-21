#!/usr/bin/env bash
# Offline test for scripts/install-from-source.sh. Uses a fake repo (fake release binary
# and fixtures), never runs cargo, and never touches the real $HOME.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
pass=0
fail=0
ok() { pass=$((pass + 1)); printf 'ok   - %s\n' "$1"; }
no() { fail=$((fail + 1)); printf 'FAIL - %s\n' "$1"; }

expect_status() { # <expected> <label>
  if [ "$status" -eq "$1" ]; then ok "$2 (rc=$status)"; else no "$2 (expected rc=$1, got rc=$status)"; fi
}
expect_contains() { # <haystack> <needle> <label>
  case "$1" in
    *"$2"*) ok "$3" ;;
    *) no "$3 (missing: $2)" ;;
  esac
}
expect_not_contains() { # <haystack> <needle> <label>
  case "$1" in
    *"$2"*) no "$3 (unexpected: $2)" ;;
    *) ok "$3" ;;
  esac
}

# ── fake repo: script + release binary + fixtures, no cargo needed ─────────────────
fake="$work/repo"
mkdir -p "$fake/scripts" "$fake/target/release" "$fake/tests/fixtures" "$fake/fontlib" \
  "$fake/docs/plot-style-examples/style1" "$work/bin"
cp "$repo/scripts/install-from-source.sh" "$fake/scripts/install-from-source.sh"
chmod 0755 "$fake/scripts/install-from-source.sh"
cp "$repo/docs/plot-style-examples/style1/default-assembly.md" "$fake/docs/plot-style-examples/style1/default-assembly.md"
cp "$repo/docs/plot-style-examples/style1/default-draw.md" "$fake/docs/plot-style-examples/style1/default-draw.md"
cat > "$fake/target/release/svg_grid" <<'EOF'
#!/usr/bin/env bash
printf 'svg_grid 0.1.0\n'
EOF
chmod 0755 "$fake/target/release/svg_grid"
printf '<svg xmlns="http://www.w3.org/2000/svg"/>\n' > "$fake/tests/fixtures/one.svg"
# A cargo that always fails: proves the tests never build.
cat > "$work/bin/cargo" <<'EOF'
#!/usr/bin/env bash
printf 'cargo must not run in this test\n' >&2
exit 99
EOF
chmod 0755 "$work/bin/cargo"
script="$fake/scripts/install-from-source.sh"

run_script() { # <home> [args...]; sets out/err/status
  local home="$1"
  shift
  if out="$(env PATH="$work/bin:$PATH" HOME="$home" bash "$script" "$@" 2>"$work/err")"; then
    status=0
  else
    status=$?
  fi
  err="$(cat "$work/err")"
}

# ── 1. --help ──────────────────────────────────────────────────────────────────────
run_script "$work/home-help" --help
expect_status 0 "--help"
expect_contains "$out" "usage: scripts/install-from-source.sh" "--help prints usage"
expect_contains "$out" "--no-build" "--help lists --no-build"
expect_contains "$out" "--no-styles" "--help lists --no-styles"
expect_contains "$out" "--check" "--help lists --check"
expect_not_contains "$out" "--project" "--help has no --project"
expect_not_contains "$out" "--no-skill" "--help has no --no-skill"
expect_not_contains "$out" "skill:" "--help has no skill step"

# ── 2. unknown flag ────────────────────────────────────────────────────────────────
run_script "$work/home-bad" --bogus
expect_status 2 "unknown flag"
expect_contains "$err" "unknown argument --bogus" "unknown flag is explained"
if [ ! -e "$work/home-bad" ]; then ok "unknown flag wrote nothing"; else no "unknown flag created HOME"; fi

# ── 3. --check with an empty prefix => rc 2, no writes ─────────────────────────────
empty_prefix="$work/prefix-empty"
run_script "$work/home-check-empty" --check --prefix "$empty_prefix" --no-fixtures --no-fonts --no-styles
expect_status 2 "--check with no binary"
expect_contains "$out" "FAIL: no binary at $empty_prefix/svg_grid" "--check names the missing binary"
expect_contains "$out" "note: styles    skipped (--no-styles)" "--check honors --no-styles"
if [ ! -e "$empty_prefix" ]; then ok "--check wrote no prefix"; else no "--check created $empty_prefix"; fi
if [ ! -e "$work/home-check-empty/svg_grid" ]; then ok "--check wrote no data root"; else no "--check created the data root"; fi

# ── 4. --check OK: binary matches build, fixtures and fonts present ────────────────
home_ok="$work/home-check-ok"
prefix_ok="$work/prefix-ok"
mkdir -p "$home_ok/svg_grid/fixtures" "$home_ok/svg_grid/fontlib" \
  "$home_ok/svg_grid/style/assembly" "$home_ok/svg_grid/style/draw" "$prefix_ok"
printf '<svg xmlns="http://www.w3.org/2000/svg"/>\n' > "$home_ok/svg_grid/fixtures/one.svg"
printf 'not really a font\n' > "$home_ok/svg_grid/fontlib/arial.ttf"
cp "$fake/docs/plot-style-examples/style1/default-assembly.md" "$home_ok/svg_grid/style/assembly/default.md"
cp "$fake/docs/plot-style-examples/style1/default-draw.md" "$home_ok/svg_grid/style/draw/default.md"
cp "$fake/target/release/svg_grid" "$prefix_ok/svg_grid"
chmod 0755 "$prefix_ok/svg_grid"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 0 "--check with a complete install"
expect_contains "$out" "OK: binary" "--check reports the binary"
expect_contains "$out" "OK: fixtures  1 files" "--check reports fixtures"
expect_contains "$out" "OK: fonts     1 faces" "--check reports fonts"
expect_contains "$out" "OK: styles" "--check reports styles"
expect_not_contains "$out" "skill" "--check has no skill lines"
if [ ! -e "$home_ok/.commandcode" ] && [ ! -e "$home_ok/.dsh" ]; then
  ok "--check installed no skill"
else
  no "--check created a skill directory"
fi

# A stale installed binary must fail.
cp "$fake/target/release/svg_grid" "$prefix_ok/svg_grid"
printf '\n# stale\n' >> "$prefix_ok/svg_grid"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 2 "--check with a stale binary"
expect_contains "$out" "is stale" "--check explains staleness"

# Missing / empty / malformed default style => --check rc 2 and names the file.
rm -f "$home_ok/svg_grid/style/draw/default.md"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 2 "--check with a missing draw style"
expect_contains "$out" "FAIL: default draw style at $home_ok/svg_grid/style/draw/default.md is missing" "--check names the missing style"
expect_not_contains "$out" "OK: styles" "--check does not say styles OK when one is missing"
expect_contains "$out" "fix:  bash" "--check styles failure carries a fix line"
printf 'no frontmatter\n' > "$home_ok/svg_grid/style/draw/default.md"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 2 "--check with a malformed draw style"
expect_contains "$out" "FAIL: default draw style at $home_ok/svg_grid/style/draw/default.md is first line must be ---" "--check explains invalid frontmatter"
printf -- "---\nname: default\ndescription:   \n---\nbody\n" > "$home_ok/svg_grid/style/draw/default.md"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 2 "--check with an empty description"
expect_contains "$out" "empty description: field" "--check explains empty description"
# An unreadable style file is a structured FAIL, never a raw awk error.
cp "$fake/docs/plot-style-examples/style1/default-draw.md" "$home_ok/svg_grid/style/draw/default.md"
chmod 000 "$home_ok/svg_grid/style/draw/default.md"
run_script "$home_ok" --check --prefix "$prefix_ok"
expect_status 2 "--check with an unreadable draw style"
expect_contains "$out" "FAIL: default draw style at $home_ok/svg_grid/style/draw/default.md is unreadable" "--check names the unreadable style"
expect_not_contains "$err" "awk:" "--check unreadable style has no raw awk error"
expect_contains "$out" "fix:  bash" "--check unreadable style carries a fix line"
chmod 644 "$home_ok/svg_grid/style/draw/default.md"
cp "$fake/docs/plot-style-examples/style1/default-draw.md" "$home_ok/svg_grid/style/draw/default.md"
cp "$fake/target/release/svg_grid" "$prefix_ok/svg_grid"
chmod 0755 "$prefix_ok/svg_grid"
run_script "$home_ok" --check --prefix "$prefix_ok" --no-styles
expect_status 0 "--check --no-styles skips the styles check"

# ── 5. --dry-run: rc 0, no build, no writes ────────────────────────────────────────
home_dry="$work/home-dry"
dry_prefix="$work/prefix-dry"
run_script "$home_dry" --dry-run --no-build --no-fixtures --no-fonts --prefix "$dry_prefix"
expect_status 0 "--dry-run"
expect_contains "$out" "dry-run: would install svg_grid -> $dry_prefix/svg_grid" "--dry-run prints the plan"
expect_contains "$out" "dry-run: would copy $fake/docs/plot-style-examples/style1/default-assembly.md -> $home_dry/svg_grid/style/assembly/default.md" "--dry-run prints the style plan"
expect_not_contains "$out" "skill" "--dry-run has no skill lines"
if [ ! -e "$dry_prefix" ]; then ok "--dry-run wrote no prefix"; else no "--dry-run created $dry_prefix"; fi
if [ ! -e "$home_dry/svg_grid" ]; then ok "--dry-run wrote no data root"; else no "--dry-run created the data root"; fi
run_script "$home_dry" --dry-run --no-build --no-fixtures --no-fonts --no-styles --prefix "$dry_prefix"
expect_status 0 "--dry-run --no-styles"
expect_contains "$out" "dry-run: would skip the default style step (--no-styles)" "--dry-run honors --no-styles"

# ── 6. install the binary + default styles (no build, no fixtures/fonts, no skill) ──
home_install="$work/home-install"
install_prefix="$work/prefix-install"
run_script "$home_install" --no-build --no-fixtures --no-fonts --prefix "$install_prefix"
expect_status 0 "binary + styles install"
if [ -x "$install_prefix/svg_grid" ]; then ok "binary is installed and executable"; else no "binary missing"; fi
expect_contains "$out" "installed: $install_prefix (svg_grid)" "install reports the location"
expect_contains "$out" "styles: default styles in $home_install/svg_grid/style (assembly/default.md, draw/default.md)" "install reports the styles"
expect_contains "$out" "fixtures: skipped (--no-fixtures)" "install reports skipped fixtures"
expect_contains "$out" "fonts: skipped (--no-fonts)" "install reports skipped fonts"
expect_not_contains "$out" "skill" "install has no skill line"
if cmp -s "$fake/docs/plot-style-examples/style1/default-assembly.md" "$home_install/svg_grid/style/assembly/default.md"; then
  ok "default assembly style is synced"
else
  no "default assembly style missing or altered"
fi
if cmp -s "$fake/docs/plot-style-examples/style1/default-draw.md" "$home_install/svg_grid/style/draw/default.md"; then
  ok "default draw style is synced"
else
  no "default draw style missing or altered"
fi
if [ ! -e "$home_install/.commandcode" ] && [ ! -e "$home_install/.dsh" ]; then
  ok "install created no skill directory"
else
  no "install created a skill directory"
fi

# --no-styles leaves no style files behind.
home_nostyle="$work/home-nostyle"
run_script "$home_nostyle" --no-build --no-fixtures --no-fonts --no-styles --prefix "$work/prefix-nostyle"
expect_status 0 "--no-styles install"
expect_contains "$out" "styles: skipped (--no-styles)" "--no-styles is reported"
if [ ! -e "$home_nostyle/svg_grid/style" ]; then ok "--no-styles wrote no style files"; else no "--no-styles created $home_nostyle/svg_grid/style"; fi

# Idempotent: overwrite a modified style and re-run; both remain intact.
printf 'stale\n' > "$home_install/svg_grid/style/assembly/default.md"
run_script "$home_install" --no-build --no-fixtures --no-fonts --prefix "$install_prefix"
expect_status 0 "re-run is idempotent"
expect_contains "$out" "svg_grid 0.1.0" "re-run reports the version"
if cmp -s "$fake/docs/plot-style-examples/style1/default-assembly.md" "$home_install/svg_grid/style/assembly/default.md"; then
  ok "re-run overwrites a modified default style"
else
  no "re-run did not restore the default style"
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
