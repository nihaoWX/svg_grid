#!/usr/bin/env bash
# Offline test for the network installer (install.sh). No network, no real GitHub:
# a fake `curl` on PATH serves a fake release tree by `cat`. Everything is in mktemp.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
installer="$repo/install.sh"
asset="svg_grid-x86_64-linux.tar.gz"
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
expect_eq() { # <actual> <expected> <label>
  if [ "$1" = "$2" ]; then ok "$3"; else no "$3 (expected '$2', got '$1')"; fi
}

# ── fake curl: serve $FAKE_ROOT/releases/... by URL path ────────────────────────────
mkdir -p "$work/bin"
cat > "$work/bin/curl" <<'EOF'
#!/usr/bin/env bash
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
if [ ! -f "$FAKE_ROOT$rel" ]; then
  printf 'curl: (22) 404 %s\n' "$url" >&2
  exit 22
fi
cat "$FAKE_ROOT$rel"
EOF
chmod 0755 "$work/bin/curl"

# ── fake release tree: latest = v0.1.0, plus a versioned v0.2.0 ─────────────────────
fake="$work/fake"
mkdir -p "$fake/releases/latest/download" "$fake/releases/download/v0.2.0" "$work/pkg"
cat > "$work/pkg/svg_grid" <<'EOF'
#!/usr/bin/env bash
printf 'svg_grid 0.1.0\n'
EOF
chmod 0755 "$work/pkg/svg_grid"
tar -czf "$fake/releases/latest/download/$asset" -C "$work/pkg" svg_grid
sha256sum "$fake/releases/latest/download/$asset" | sed "s# .*/# #" > "$fake/releases/latest/download/SHA256SUMS"

mkdir -p "$work/pkg2"
cat > "$work/pkg2/svg_grid" <<'EOF'
#!/usr/bin/env bash
printf 'svg_grid 0.2.0\n'
EOF
chmod 0755 "$work/pkg2/svg_grid"
tar -czf "$fake/releases/download/v0.2.0/$asset" -C "$work/pkg2" svg_grid
sha256sum "$fake/releases/download/v0.2.0/$asset" | sed "s# .*/# #" > "$fake/releases/download/v0.2.0/SHA256SUMS"

# Default style sources served from the fake main branch.
mkdir -p "$fake/raw/docs/plot-style-examples/style1"
printf -- '---\nname: default\ndescription: 默认组图风格\n---\n\n# assembly body\n' \
  > "$fake/raw/docs/plot-style-examples/style1/default-assembly.md"
printf -- '---\nname: default\ndescription: 默认调图/出图风格\n---\n\n# draw body\n' \
  > "$fake/raw/docs/plot-style-examples/style1/default-draw.md"

# A release with a deliberately wrong checksum.
bad="$work/fake-bad"
cp -a "$fake" "$bad"
printf '%064d  %s\n' 0 "$asset" > "$bad/releases/latest/download/SHA256SUMS"

run_install() { # <fake-root> [args...]; sets out/err/status
  local root="$1"
  shift
  : > "$work/curl.log"
  if out="$(env PATH="$work/bin:$PATH" HOME="$work/home" \
      FAKE_ROOT="$root" FAKE_CURL_LOG="$work/curl.log" FAKE_LATEST_TAG="${latest_tag:-v0.1.0}" \
      bash "$installer" "$@" 2>"$work/err")"; then
    status=0
  else
    status=$?
  fi
  err="$(cat "$work/err")"
}

# ── 1. valid checksum installs the binary ──────────────────────────────────────────
prefix="$work/prefix1"
run_install "$fake" --prefix "$prefix"
expect_status 0 "valid checksum"
if [ -x "$prefix/svg_grid" ]; then ok "binary is installed and executable"; else no "binary missing at $prefix/svg_grid"; fi
expect_eq "$("$prefix/svg_grid" --version 2>/dev/null || true)" "svg_grid 0.1.0" "installed binary runs"
expect_contains "$out" "installed: $prefix/svg_grid" "reports the install location"
expect_contains "$(cat "$work/curl.log")" "/releases/latest/download/$asset" "uses the latest asset URL"
expect_contains "$(cat "$work/curl.log")" "https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-assembly.md" "downloads the default assembly style from main"
expect_contains "$(cat "$work/curl.log")" "https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-draw.md" "downloads the default draw style from main"
home_style="$work/home/svg_grid/style"
if cmp -s "$fake/raw/docs/plot-style-examples/style1/default-assembly.md" "$home_style/assembly/default.md"; then
  ok "default assembly style is installed"
else
  no "default assembly style missing or altered"
fi
if cmp -s "$fake/raw/docs/plot-style-examples/style1/default-draw.md" "$home_style/draw/default.md"; then
  ok "default draw style is installed"
else
  no "default draw style missing or altered"
fi
expect_contains "$out" "styles: $home_style/assembly/default.md and $home_style/draw/default.md" "install reports the styles"
expect_not_contains "$out" "installs the svg_grid binary only" "install no longer says binary only"

# The archive must contain the binary only (no skill, no fonts, no fixtures).
entries="$(tar -tzf "$fake/releases/latest/download/$asset")"
expect_eq "$entries" "svg_grid" "latest archive contains only svg_grid"
case "$entries" in
  *general-figure-guide*|*nh-figure*|*.ttf|*fixtures*) no "latest archive leaks skill/fonts/fixtures";;
  *) ok "latest archive has no skill/fonts/fixtures";;
esac

# ── 2. tampered checksum => non-zero, nothing written ──────────────────────────────
badprefix="$work/prefix-bad"
run_install "$bad" --prefix "$badprefix"
if [ "$status" -ne 0 ]; then ok "tampered checksum fails (rc=$status)"; else no "tampered checksum exited 0"; fi
expect_contains "$err" "SHA256 mismatch" "tampered checksum is reported"
expect_contains "$err" "nothing was installed" "tampered checksum says nothing was installed"
if [ ! -e "$badprefix" ]; then ok "tampered checksum wrote no files"; else no "tampered checksum created $badprefix"; fi

# ── 2b. a failed style download preserves existing binary and styles ───────────────
prefix_before="$(cat "$prefix/svg_grid")"
printf 'existing assembly marker\n' > "$home_style/assembly/default.md"
printf 'existing draw marker\n' > "$home_style/draw/default.md"
if out="$(env PATH="$work/bin:$PATH" HOME="$work/home" FAKE_ROOT="$fake" FAKE_FAIL_RAW=1 \
    bash "$installer" --prefix "$work/prefix-style-fail" 2>"$work/err")"; then
  status=0
else
  status=$?
fi
err="$(cat "$work/err")"
if [ "$status" -ne 0 ]; then ok "failed style download fails (rc=$status)"; else no "failed style download exited 0"; fi
expect_contains "$err" "style download failed" "failed style download is reported"
expect_contains "$err" "Fix:" "failed style download carries Fix:"
expect_eq "$(cat "$home_style/assembly/default.md")" "existing assembly marker" "failed download preserves the existing assembly style"
expect_eq "$(cat "$home_style/draw/default.md")" "existing draw marker" "failed download preserves the existing draw style"
if [ ! -e "$work/prefix-style-fail" ]; then ok "failed style download writes no binary"; else no "failed style download created the prefix"; fi
expect_eq "$(cat "$prefix/svg_grid")" "$prefix_before" "failed style download leaves the installed binary untouched"
# Restore the installed default styles for the --check tests.
cp "$fake/raw/docs/plot-style-examples/style1/default-assembly.md" "$home_style/assembly/default.md"
cp "$fake/raw/docs/plot-style-examples/style1/default-draw.md" "$home_style/draw/default.md"

# A downloaded style with invalid frontmatter is rejected before anything is written.
badstyle="$work/fake-badstyle"
cp -a "$fake" "$badstyle"
printf 'not frontmatter\n' > "$badstyle/raw/docs/plot-style-examples/style1/default-draw.md"
run_install "$badstyle" --prefix "$work/prefix-badstyle"
if [ "$status" -ne 0 ]; then ok "malformed downloaded style fails (rc=$status)"; else no "malformed downloaded style exited 0"; fi
expect_contains "$err" "style is first line must be ---" "malformed downloaded style is reported"
expect_eq "$(cat "$home_style/draw/default.md")" "$(cat "$fake/raw/docs/plot-style-examples/style1/default-draw.md")" "malformed downloaded style preserves the existing draw style"
if [ ! -e "$work/prefix-badstyle" ]; then ok "malformed downloaded style writes no binary"; else no "malformed downloaded style created the prefix"; fi

# ── 3. dry-run writes nothing ──────────────────────────────────────────────────────
dryprefix="$work/prefix-dry"
run_install "$fake" --prefix "$dryprefix" --dry-run
expect_status 0 "dry-run"
expect_contains "$out" "/releases/latest/download/$asset" "dry-run prints the asset URL"
expect_contains "$out" "dry-run: binary     $dryprefix/svg_grid" "dry-run prints the destination"
expect_contains "$out" "dry-run: style      $work/home/svg_grid/style/assembly/default.md <- https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-assembly.md" "dry-run prints the assembly style plan"
expect_contains "$out" "dry-run: style      $work/home/svg_grid/style/draw/default.md <- https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-draw.md" "dry-run prints the draw style plan"
expect_not_contains "$out" "dry-run: note       binary only" "dry-run note mentions the styles"
if [ ! -e "$dryprefix" ]; then ok "dry-run wrote nothing"; else no "dry-run created $dryprefix"; fi
expect_eq "$(wc -l < "$work/curl.log" | tr -d ' ')" "0" "dry-run made no network calls"

# ── 4. --version selects the versioned URL and normalizes a missing v ──────────────
vprefix="$work/prefix-v2"
run_install "$fake" --prefix "$vprefix" --version=0.2.0
expect_status 0 "--version=0.2.0"
expect_contains "$(cat "$work/curl.log")" "/releases/download/v0.2.0/$asset" "versioned asset URL"
expect_eq "$("$vprefix/svg_grid" --version 2>/dev/null || true)" "svg_grid 0.2.0" "versioned binary installed"

# ── 5. --check: current, stale, absent, hard error ─────────────────────────────────
latest_tag="v0.1.0"
run_install "$fake" --prefix "$prefix" --check
expect_status 0 "--check when current"
expect_contains "$out" "status:    up to date" "--check says up to date"
expect_contains "$out" "latest:    v0.1.0" "--check prints the latest tag"
expect_contains "$out" "PATH:" "--check reports PATH presence"
expect_contains "$out" "styles:    default styles present" "--check reports the default styles"
expect_not_contains "$out" "skill" "--check has no skill lines"

# Missing style file => --check rc 2 and names the file.
mv "$home_style/draw/default.md" "$work/draw-style.bak"
latest_tag="v0.1.0"
run_install "$fake" --prefix "$prefix" --check
expect_status 2 "--check when a default style is missing"
expect_contains "$out" "styles:    default draw style missing at $home_style/draw/default.md" "--check names the missing style"
expect_not_contains "$out" "status:    up to date" "--check does not say up to date when a style is missing"
mv "$work/draw-style.bak" "$home_style/draw/default.md"

# Malformed style frontmatter => --check rc 2.
printf 'bad\n' > "$home_style/assembly/default.md"
run_install "$fake" --prefix "$prefix" --check
expect_status 2 "--check when a default style is malformed"
expect_contains "$out" "styles:    default assembly style first line must be --- at $home_style/assembly/default.md" "--check reports malformed style frontmatter"

# Unreadable style file => --check rc 2 with a structured reason, not a raw awk error.
cp "$fake/raw/docs/plot-style-examples/style1/default-assembly.md" "$home_style/assembly/default.md"
chmod 000 "$home_style/assembly/default.md"
run_install "$fake" --prefix "$prefix" --check
expect_status 2 "--check when a default style is unreadable"
expect_contains "$out" "styles:    default assembly style unreadable at $home_style/assembly/default.md" "--check reports unreadable style"
expect_not_contains "$err" "awk:" "--check unreadable style has no raw awk error"
chmod 644 "$home_style/assembly/default.md"
cp "$fake/raw/docs/plot-style-examples/style1/default-assembly.md" "$home_style/assembly/default.md"

latest_tag="v0.2.0"
run_install "$fake" --prefix "$prefix" --check
expect_status 2 "--check when stale"
expect_contains "$out" "status:    not up to date" "--check says not up to date"

latest_tag="v0.1.0"
run_install "$fake" --prefix "$work/prefix-absent" --check
expect_status 2 "--check when absent"
expect_contains "$out" "binary: absent" "--check reports absence"

latest_tag="v0.1.0"
if out="$(env PATH="$work/bin:$PATH" HOME="$work/home" FAKE_ROOT="$fake" \
    FAKE_CURL_FAIL=1 FAKE_LATEST_TAG=v0.1.0 bash "$installer" --prefix "$prefix" --check 2>"$work/err")"; then
  status=0
else
  status=$?
fi
expect_status 1 "--check on a network hard error"
expect_contains "$(cat "$work/err")" "cannot determine the latest release" "hard error is explained"

# ── 6. argument handling ───────────────────────────────────────────────────────────
run_install "$fake" --help
expect_status 0 "--help"
expect_contains "$out" "usage: install.sh" "--help prints usage"
expect_contains "$out" "default style" "--help mentions the default styles"
expect_contains "$out" "does NOT" "--help says what is not installed"
expect_contains "$out" "install fixtures" "--help still points source install for fixtures/fonts"
expect_not_contains "$out" "installs the binary ONLY" "--help no longer says binary ONLY"
expect_not_contains "$out" "installs the agent skill" "--help does not claim the skill is installed"
run_install "$fake" --bogus
expect_status 2 "unknown flag"
expect_contains "$err" "unknown argument --bogus" "unknown flag is explained"

# ── 7. install.ps1 PATH registry guard ──────────────────────────────────────────────
# SetEnvironmentVariable('Path') always writes REG_SZ, and GetEnvironmentVariable
# expands %VAR% before it is written back; either silently corrupts other installers'
# PATH entries. Linux cannot run PowerShell end to end, so guard the source too.
ps1="$repo/install.ps1"
if [ -f "$ps1" ]; then
  ok "install.ps1 exists"
else
  no "install.ps1 exists"
fi
if [ -f "$ps1" ] && grep -Fq "SetEnvironmentVariable('Path'" "$ps1"; then
  no "install.ps1 must not call SetEnvironmentVariable('Path')"
else
  ok "install.ps1 does not call SetEnvironmentVariable('Path')"
fi
if [ -f "$ps1" ] && grep -Fq "GetEnvironmentVariable('Path'" "$ps1"; then
  no "install.ps1 must not read PATH via GetEnvironmentVariable"
else
  ok "install.ps1 does not read PATH via GetEnvironmentVariable"
fi
if [ -f "$ps1" ] && grep -Fq '[Microsoft.Win32.Registry]::GetValue(' "$ps1"; then
  no "install.ps1 must not read PATH via Registry.GetValue (it expands REG_EXPAND_SZ)"
else
  ok "install.ps1 does not read PATH via Registry.GetValue"
fi
if [ -f "$ps1" ] && grep -Fq 'DoNotExpandEnvironmentNames' "$ps1"; then
  ok "install.ps1 reads PATH raw with DoNotExpandEnvironmentNames"
else
  no "install.ps1 reads PATH raw with DoNotExpandEnvironmentNames"
fi
if [ -f "$ps1" ] && grep -Fq '[Microsoft.Win32.Registry]::SetValue' "$ps1" && grep -Fq 'RegistryValueKind' "$ps1"; then
  ok "install.ps1 writes PATH through Registry.SetValue with a preserved kind"
else
  no "install.ps1 writes PATH through Registry.SetValue with a preserved kind"
fi

# ── 8. install.ps1 default style guards (static: PowerShell is not run on Linux) ────
if [ -f "$ps1" ] && grep -Fq "default-assembly.md" "$ps1" && grep -Fq "default-draw.md" "$ps1"; then
  ok "install.ps1 references both default style sources"
else
  no "install.ps1 references both default style sources"
fi
if [ -f "$ps1" ] && grep -Fq "raw.githubusercontent.com/\$Repo/main" "$ps1"; then
  ok "install.ps1 reads the default styles from main raw URLs"
else
  no "install.ps1 reads the default styles from main raw URLs"
fi
if [ -f "$ps1" ] && grep -Fq "svg_grid\\style" "$ps1" && grep -Fq "assembly\\default.md" "$ps1" && grep -Fq "draw\\default.md" "$ps1"; then
  ok "install.ps1 targets <home>\\svg_grid\\style\\{assembly,draw}\\default.md"
else
  no "install.ps1 targets <home>\\svg_grid\\style\\{assembly,draw}\\default.md"
fi
if [ -f "$ps1" ] && grep -Fq "Get-StyleProblem" "$ps1" && grep -Fq "Install-StyleFile" "$ps1"; then
  ok "install.ps1 validates styles and stages them through temp files"
else
  no "install.ps1 validates styles and stages them through temp files"
fi
if [ -f "$ps1" ] && grep -Fq "dry-run: style" "$ps1"; then
  ok "install.ps1 DryRun prints the style plan"
else
  no "install.ps1 DryRun prints the style plan"
fi
if [ -f "$ps1" ] && ! grep -Fq "installs the svg_grid binary only" "$ps1" && grep -Fq "default styles only" "$ps1"; then
  ok "install.ps1 notes mention the default styles, never the skill"
else
  no "install.ps1 notes mention the default styles, never the skill"
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
