#!/usr/bin/env bash
# install.sh — network installer for the prebuilt svg_grid binary (Linux x86_64).
#
#   curl -fsSL https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.sh | bash
#   bash <(curl -fsSL https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.sh)
#
# Downloads the fixed-name release asset (svg_grid-x86_64-linux.tar.gz), verifies its
# SHA256 against SHA256SUMS, and installs the single svg_grid binary plus the two default
# style prompts (assembly and draw) into the data root `$HOME/svg_grid/style/`. It does
# NOT install fixtures, fonts, or the agent skill: Arial / Times New Roman are proprietary,
# and the skill lives in the repository at docs/general-figure-guide/. For fixtures and
# fonts install from source with `bash scripts/install-from-source.sh`.
# Pipe-safe: never reads $0 or BASH_SOURCE.
set -euo pipefail

REPO="nihaoWX/svg_grid"
BASE="https://github.com/$REPO"
RAW="https://raw.githubusercontent.com/$REPO/main"
ASSET="svg_grid-x86_64-linux.tar.gz"
STYLE_ASSEMBLY_URL="$RAW/docs/plot-style-examples/style1/default-assembly.md"
STYLE_DRAW_URL="$RAW/docs/plot-style-examples/style1/default-draw.md"

tmpdir=""
cleanup() { if [ -n "$tmpdir" ] && [ -d "$tmpdir" ]; then rm -rf -- "$tmpdir"; fi; }
trap cleanup EXIT HUP INT TERM

usage() {
  cat <<'EOF'
usage: install.sh [--prefix <dir>] [--version <vX.Y.Z>] [--dry-run] [--check] [--help]

Install the prebuilt svg_grid binary from a GitHub release and the two default style
prompts (assembly and draw) from the main branch. The binary is copied into <prefix>
(default: $HOME/.local/bin), and the styles go to $HOME/svg_grid/style/{assembly,draw}/
default.md. This installer installs the binary and the default styles ONLY: it does NOT
install fixtures, fonts, or the agent skill.

  --prefix <dir>   where svg_grid goes (default: $HOME/.local/bin)
  --version <tag>  install a specific release (vX.Y.Z; a missing leading v is added)
  --dry-run        print the download URLs and destinations; write and download nothing
  --check          read-only: check the installed binary against the latest release and
                   that both default style files exist; exit 0 if current, 2 if absent,
                   stale or styles missing, 1 on a hard error
  -h, --help       print this text and exit 0

The agent skill is not shipped in the release. It lives in the repository at
docs/general-figure-guide/; see the "给 agent 的提示词" section of README.md.
For fixtures and fonts, install from source: bash scripts/install-from-source.sh
EOF
}

die() { # die <one-line failure> <fix>
  printf 'install.sh: %s\n' "$1" >&2
  printf 'Fix: %s\n' "$2" >&2
  exit 1
}

canon() { # absolute path, no trailing slashes; the path need not exist
  local path="$1"
  case "$path" in
    '~'|'~/'*)
      [ -n "${HOME:-}" ] || die "cannot expand '~' because HOME is not set" "pass an absolute --prefix instead"
      case "$path" in
        '~') path="$HOME" ;;
        *) path="$HOME/${path#'~/'}" ;;
      esac ;;
  esac
  case "$path" in
    /*) ;;
    *) path="$PWD/$path" ;;
  esac
  if command -v realpath >/dev/null 2>&1; then
    realpath -m -- "$path"
  else
    while [ "${path%/}" != "$path" ]; do path="${path%/}"; done
    [ -n "$path" ] || path="/"
    printf '%s\n' "$path"
  fi
}

on_path() {
  local want entry
  want="$(canon "$1")"
  local IFS=:
  for entry in $PATH; do
    [ -n "$entry" ] || continue
    [ "$(canon "$entry")" = "$want" ] && return 0
  done
  return 1
}

style_problem() { # <file>: print one problem when the style frontmatter is invalid; empty when OK
  if [ ! -e "$1" ]; then printf 'missing'; return; fi
  if [ ! -r "$1" ]; then printf 'unreadable'; return; fi
  if [ ! -s "$1" ]; then printf 'empty'; return; fi
  awk '
    function trim(v) { gsub(/^[ \t\r]+|[ \t\r]+$/, "", v); return v }
    { line = $0; sub(/\r$/, "", line) }
    NR == 1 { if (line != "---") { bad = "first line must be ---"; exit } next }
    closed { next }
    line == "---" { closed = 1; next }
    {
      pos = index(line, ":")
      if (pos == 0) { next }
      key = trim(substr(line, 1, pos - 1)); val = trim(substr(line, pos + 1))
      if (key == "name") { ns = 1; name = val }
      if (key == "description") { ds = 1; desc = val }
    }
    END {
      if (bad != "") { print bad; exit }
      if (!closed) { print "frontmatter block has no closing --- line"; exit }
      if (!ns) { print "missing name: field"; exit }
      if (name == "") { print "empty name: field"; exit }
      if (!ds) { print "missing description: field"; exit }
      if (desc == "") { print "empty description: field"; exit }
    }' "$1"
}

write_style() { # <src> <dst>: copy through a temp file in dst's directory (existing files stay intact on failure)
  local src="$1" dst="$2" dir tmp
  dir="$(dirname -- "$dst")"
  mkdir -p -- "$dir" || die "cannot create the style directory $dir" "check that $HOME/svg_grid is writable"
  tmp="$dst.tmp.$$"
  if ! cp -f -- "$src" "$tmp"; then
    rm -f -- "$tmp"
    die "cannot stage the default style into $dir" "check that $dir is writable"
  fi
  if ! mv -f -- "$tmp" "$dst"; then
    rm -f -- "$tmp"
    die "cannot install the default style into $dst" "check that $dir is writable"
  fi
}

# ── arguments ───────────────────────────────────────────────────────────────────────
prefix=""
prefix_given=0
version=""
version_given=0
dry_run=0
check=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix)
      [ $# -ge 2 ] || { printf 'install.sh: missing value for --prefix\n' >&2; usage >&2; exit 2; }
      prefix="$2"; prefix_given=1; shift 2 ;;
    --prefix=*) prefix="${1#--prefix=}"; prefix_given=1; shift ;;
    --version)
      [ $# -ge 2 ] || { printf 'install.sh: missing value for --version\n' >&2; usage >&2; exit 2; }
      version="$2"; version_given=1; shift 2 ;;
    --version=*) version="${1#--version=}"; version_given=1; shift ;;
    --dry-run) dry_run=1; shift ;;
    --check) check=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) printf 'install.sh: unknown argument %s\n' "$1" >&2; usage >&2; exit 2 ;;
  esac
done

if [ "$prefix_given" -eq 1 ]; then
  [ -n "$prefix" ] || { printf 'install.sh: empty --prefix\n' >&2; exit 2; }
else
  [ -n "${HOME:-}" ] || die "HOME is not set and no --prefix was given" "export HOME=<your home directory>, or pass --prefix <dir>"
  prefix="$HOME/.local/bin"
fi
if [ "$version_given" -eq 1 ] && [ -z "$version" ]; then
  printf 'install.sh: empty --version\n' >&2
  exit 2
fi
prefix="$(canon "$prefix")"
if [ -n "$version" ]; then
  case "$version" in v*) ;; *) version="v$version" ;; esac
fi
home_base="${HOME:-}"
if [ -z "$home_base" ]; then home_base="${USERPROFILE:-}"; fi
[ -n "$home_base" ] ||
  die "HOME and USERPROFILE are not set, so the default styles cannot be installed" "export HOME=<your home directory>, then re-run install.sh"
style_root="$(canon "$home_base/svg_grid/style")"
style_assembly_dst="$style_root/assembly/default.md"
style_draw_dst="$style_root/draw/default.md"

# ── platform ────────────────────────────────────────────────────────────────────────
os="$(uname -s 2>/dev/null || true)"
arch="$(uname -m 2>/dev/null || true)"
case "$os" in
  Linux) ;;
  Darwin)
    die "prebuilt svg_grid binaries are published for Linux x86_64 and Windows x86_64 only (there is no macOS asset)" \
      "on macOS install from source: git clone https://github.com/$REPO && bash scripts/install-from-source.sh" ;;
  *)
    die "unsupported operating system '$os' (prebuilt binaries exist for Linux x86_64 and Windows x86_64)" \
      "on other systems install from source: bash scripts/install-from-source.sh" ;;
esac
case "$arch" in
  x86_64|amd64) ;;
  aarch64|arm64)
    die "Linux $arch is not yet supported (only x86_64 prebuilt binaries are published)" \
      "install from source instead: git clone https://github.com/$REPO && bash scripts/install-from-source.sh" ;;
  *)
    die "unsupported CPU architecture '$arch' (only x86_64 is published)" \
      "install from source instead: git clone https://github.com/$REPO && bash scripts/install-from-source.sh" ;;
esac

if [ -n "$version" ]; then
  download_base="$BASE/releases/download/$version"
else
  download_base="$BASE/releases/latest/download"
fi

# ── --dry-run: print the plan, write nothing, download nothing ───────────────────────
if [ "$dry_run" -eq 1 ]; then
  printf 'dry-run: no files will be written\n'
  printf 'dry-run: asset      %s/%s\n' "$download_base" "$ASSET"
  printf 'dry-run: checksums  %s/SHA256SUMS\n' "$download_base"
  printf 'dry-run: binary     %s/svg_grid\n' "$prefix"
  printf 'dry-run: style      %s <- %s\n' "$style_assembly_dst" "$STYLE_ASSEMBLY_URL"
  printf 'dry-run: style      %s <- %s\n' "$style_draw_dst" "$STYLE_DRAW_URL"
  printf 'dry-run: note       binary + default styles only; fixtures, fonts and the skill are not installed\n'
  exit 0
fi

# ── --check: compare the installed binary with the latest release ────────────────────
if [ "$check" -eq 1 ]; then
  command -v curl >/dev/null 2>&1 ||
    die "curl not found (needed to ask GitHub for the latest release)" "install curl, then re-run: install.sh --check"
  styles_bad=0
  for pair in "assembly:$style_assembly_dst" "draw:$style_draw_dst"; do
    style_kind="${pair%%:*}"
    style_file="${pair#*:}"
    style_issue="$(style_problem "$style_file")"
    if [ -n "$style_issue" ]; then
      styles_bad=1
      printf 'styles:    default %s style %s at %s\n' "$style_kind" "$style_issue" "$style_file"
    fi
  done
  if [ "$styles_bad" -eq 0 ]; then
    printf 'styles:    default styles present (%s, %s)\n' "$style_assembly_dst" "$style_draw_dst"
  fi
  installed_bin="$prefix/svg_grid"
  if [ ! -x "$installed_bin" ]; then
    printf 'binary: absent (%s)\n' "$installed_bin"
    printf 'latest: not checked (no installed binary)\n'
    printf 'Fix: install it with: curl -fsSL %s/install.sh | bash\n' "$RAW" >&2
    exit 2
  fi
  latest_url="$(curl -fsSIL -o /dev/null -w '%{url_effective}' "$BASE/releases/latest" 2>/dev/null)" ||
    die "cannot determine the latest release (GitHub did not answer)" "check your network connection, then re-run: install.sh --check"
  latest_tag="${latest_url##*/}"
  case "$latest_tag" in
    v*) ;;
    *) die "cannot determine the latest release tag (got '$latest_tag')" "check your network connection, then re-run: install.sh --check" ;;
  esac
  installed_line="$("$installed_bin" --version 2>/dev/null)" ||
    die "the installed binary does not run: $installed_bin" "reinstall it: curl -fsSL $RAW/install.sh | bash"
  installed_ver="${installed_line##* }"
  latest_ver="${latest_tag#v}"
  printf 'installed: %s (%s)\n' "$installed_line" "$installed_bin"
  printf 'latest:    %s\n' "$latest_tag"
  if on_path "$prefix"; then
    printf 'PATH:      %s is on PATH\n' "$prefix"
  else
    printf 'PATH:      %s is not on PATH (informational; add it with: export PATH="%s:$PATH")\n' "$prefix" "$prefix"
  fi
  if [ "$installed_ver" = "$latest_ver" ] && [ "$styles_bad" -eq 0 ]; then
    printf 'status:    up to date\n'
    exit 0
  fi
  if [ "$installed_ver" = "$latest_ver" ]; then
    printf 'status:    binary up to date, but default styles are missing or invalid\n'
  else
    printf 'status:    not up to date (%s installed, %s available)\n' "$installed_ver" "$latest_ver"
  fi
  printf 'Fix: re-run the installer: curl -fsSL %s/install.sh | bash\n' "$RAW" >&2
  exit 2
fi

# ── dependencies ────────────────────────────────────────────────────────────────────
missing=""
for cmd in curl tar; do
  command -v "$cmd" >/dev/null 2>&1 || missing="$missing $cmd"
done
[ -z "$missing" ] ||
  die "missing required command(s):$missing" "install them (Debian/Ubuntu: apt-get install curl tar), then re-run the installer"
sha_kind=""
if command -v sha256sum >/dev/null 2>&1; then
  sha_kind="sha256sum"
elif command -v shasum >/dev/null 2>&1; then
  sha_kind="shasum"
else
  die "no SHA-256 tool found (need sha256sum or shasum)" "install coreutils (sha256sum) or perl (shasum), then re-run the installer"
fi
sha_of() {
  if [ "$sha_kind" = "sha256sum" ]; then
    sha256sum -- "$1" | cut -d' ' -f1
  else
    shasum -a 256 -- "$1" | cut -d' ' -f1
  fi
}

# ── download + verify (nothing is installed before the checksum matches) ─────────────
tmpdir="$(mktemp -d "${TMPDIR:-/tmp}/svg_grid-install.XXXXXX")" ||
  die "cannot create a temporary directory" "check that ${TMPDIR:-/tmp} is writable"
archive="$tmpdir/$ASSET"
sums="$tmpdir/SHA256SUMS"
download() { # <url> <file>
  if ! curl -fsSL "$1" > "$2"; then
    die "download failed: $1" "check your network connection, then re-run the installer (or pass --version <vX.Y.Z>)"
  fi
}
download "$download_base/$ASSET" "$archive"
download "$download_base/SHA256SUMS" "$sums"

expected="$(awk -v name="$ASSET" '{ n=$2; sub(/^\*/, "", n); if (n == name) { print tolower($1); exit } }' "$sums" | tr -d '\r')"
[ -n "$expected" ] ||
  die "SHA256SUMS has no entry for $ASSET" "the release is incomplete; download the asset manually from $BASE/releases"
actual="$(sha_of "$archive")"
[ "$actual" = "$expected" ] ||
  die "SHA256 mismatch for $ASSET (expected $expected, got $actual) - nothing was installed" \
    "re-download; if it persists the release asset itself is corrupt"

# ── extract + validate the archive layout ───────────────────────────────────────────
mkdir -p "$tmpdir/extract"
tar -xzf "$archive" -C "$tmpdir/extract" ||
  die "cannot extract $ASSET (corrupt or not a tar.gz)" "download the asset manually from $BASE/releases and inspect it"
staged="$tmpdir/extract"
[ -f "$staged/svg_grid" ] ||
  die "the archive has no svg_grid binary" "download the asset manually from $BASE/releases and inspect it"

# ── download the default styles into the temp dir before anything is written ────────
style_stage_assembly="$tmpdir/default-assembly.md"
style_stage_draw="$tmpdir/default-draw.md"
style_download() { # <url> <file>
  if ! curl -fsSL "$1" > "$2"; then
    die "style download failed: $1" "check your network connection, then re-run the installer (nothing was installed)"
  fi
}
style_download "$STYLE_ASSEMBLY_URL" "$style_stage_assembly"
style_download "$STYLE_DRAW_URL" "$style_stage_draw"
for pair in "assembly:$style_stage_assembly:$STYLE_ASSEMBLY_URL" "draw:$style_stage_draw:$STYLE_DRAW_URL"; do
  style_kind="${pair%%:*}"
  rest="${pair#*:}"
  style_file="${rest%%:*}"
  style_url="${rest#*:}"
  style_issue="$(style_problem "$style_file")"
  if [ -n "$style_issue" ]; then
    die "downloaded default $style_kind style is $style_issue ($style_url)" "check your network connection, then re-run the installer (nothing was installed)"
  fi
done

# ── install the binary ──────────────────────────────────────────────────────────────
mkdir -p -- "$prefix" || die "cannot create the install directory $prefix" "pass a writable --prefix, or create $prefix yourself"
cp -f -- "$staged/svg_grid" "$prefix/svg_grid" || die "cannot copy the binary into $prefix" "check that $prefix is writable"
chmod 0755 "$prefix/svg_grid" || die "cannot make $prefix/svg_grid executable" "check the permissions of $prefix"

# ── install the default styles ──────────────────────────────────────────────────────
write_style "$style_stage_assembly" "$style_assembly_dst"
write_style "$style_stage_draw" "$style_draw_dst"

# ── report ─────────────────────────────────────────────────────────────────────────
installed_line="$("$prefix/svg_grid" --version)" ||
  die "the installed binary does not run: $prefix/svg_grid" "check it with: $prefix/svg_grid --version"
printf '%s\n' "$installed_line"
printf 'installed: %s/svg_grid\n' "$prefix"
if on_path "$prefix"; then
  printf 'PATH: %s is on PATH\n' "$prefix"
else
  printf 'PATH: %s is not on PATH - add it with: export PATH="%s:$PATH"\n' "$prefix" "$prefix"
fi
printf 'styles: %s and %s\n' "$style_assembly_dst" "$style_draw_dst"
printf 'note: this installer installs the svg_grid binary and the two default styles only.\n'
printf 'note: the agent skill is NOT in the release; it lives at docs/general-figure-guide/ in the repository.\n'
printf 'note: see the "给 agent 的提示词" section of README.md before producing figures.\n'
printf 'note: fixtures and fonts are NOT installed (Arial / Times New Roman are proprietary).\n'
printf 'note: for fixtures and fonts, install from source: bash scripts/install-from-source.sh\n'
