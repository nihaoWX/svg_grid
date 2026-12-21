#!/usr/bin/env bash
# scripts/install-from-source.sh — FOR DEVELOPERS: build svg_grid from THIS repo's source
# and install the data (fixture corpus + font library + default styles) on this machine.
#
# This is the developer (source) path. Two artifacts, both idempotent, no symlinks:
#   1) the ONE binary `svg_grid` — release-built from this crate (`src/convert/` is a
#      module of it, so `svg_grid convert …` is a subcommand, not a second executable),
#      copied into <prefix> (default ~/.local/bin);
#   2) the data the binary reads at runtime — the fixture corpus, the font library and
#      the two default styles, synced into the data root `$HOME/svg_grid/` (the same
#      root a `cargo run` uses).
# Re-run this after every change to the code. This script does NOT install the agent
# skill: the skill is a using-side artifact at `docs/general-figure-guide/`, copied by the
# agent into its own harness directory (see the README's "给 agent 的提示词" section).
# For a prebuilt binary + default styles (no fixtures or fonts), use the network
# installer `bash install.sh` (or `install.ps1` on Windows) instead.
#
#   scripts/install-from-source.sh [--prefix <dir>] [--no-fixtures] [--no-styles]
#              [--no-fonts] [--no-build] [--dry-run] [--check] [--help]
#
# Output is English, one fact per line. A failure exits non-zero with one sentence plus
# a `Fix:` line. `--dry-run` writes nothing.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$here/.." && pwd)"
self="$repo_root/scripts/install-from-source.sh"
prog="scripts/install-from-source.sh"
main_crate="$repo_root"
main_bin="$repo_root/target/release/svg_grid"
fixtures_src="$repo_root/tests/fixtures"
font_script="$repo_root/fontlib/setup.sh"
style_src_dir="$repo_root/docs/plot-style-examples/style1"
style_assembly_src="$style_src_dir/default-assembly.md"
style_draw_src="$style_src_dir/default-draw.md"
# The converter used to be a separate crate installed as its own binary; since R42 it
# is the `src/convert/` module, so an older `svg_grid_convert` left in <prefix> would
# shadow nothing but confuse `command -v`. It is removed once and said out loud
# (never silently).
stale_convert="svg_grid_convert"

usage() {
  cat <<'EOF'
usage: scripts/install-from-source.sh [--prefix <dir>] [--no-fixtures] [--no-styles]
                   [--no-fonts] [--no-build] [--dry-run] [--check] [--help]

Build svg_grid from this repo's source (release), copy that ONE binary into <prefix>, then
sync the fixture corpus, the font library and the two default styles (assembly and draw)
into the data root $HOME/svg_grid. The dialect converter is a module of svg_grid
(`svg_grid convert …`), so no second executable is installed — an older `svg_grid_convert`
left in <prefix> by a previous install is removed and reported. Safe to re-run: the binary
is overwritten, identical fixture/style files are left alone. This script does NOT install
the agent skill (it lives at docs/general-figure-guide/ in the repository and is copied by
the using agent).

  --prefix <dir>   where the binary goes (default: $HOME/.local/bin)
  --no-fixtures    skip the fixture step (no corpus is installed; `doctor` then needs
                   --fixtures or $SVG_GRID_FIXTURES)
  --no-styles      skip the default style step (no styles are copied into
                   $HOME/svg_grid/style)
  --no-fonts       skip the font step (leave fonts out of the data root)
  --no-build       skip the build (use the release binary already in target/release)
  --dry-run        print what would be done, write nothing
  --check          read-only: verify the installed binary, fixtures, fonts and default
                   styles; write nothing; exits 2 with a `Fix:` line per item not satisfied
  -h, --help       print this text and exit 0
EOF
}

die() { # die <one-line failure> <fix>
  printf '%s: %s\n' "$prog" "$1" >&2
  printf 'Fix: %s\n' "$2" >&2
  exit 1
}

canon() { # absolute path, no trailing slashes; the path need not exist
  local path="$1"
  case "$path" in
    '~') path="$HOME" ;;
    '~/'*) path="$HOME/${path#'~/'}" ;;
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

count_faces() { # <dir> -> font files svg_grid would load (recursive, like fontdb)
  if [ -d "$1" ]; then
    find "$1" -type f \( -name '*.ttf' -o -name '*.otf' -o -name '*.ttc' \) 2>/dev/null |
      wc -l | tr -d ' '
  else
    printf '0'
  fi
}

count_svgs() { # <dir> -> corpus files (`doctor` registers *.svg)
  if [ -d "$1" ]; then
    find "$1" -type f -name '*.svg' 2>/dev/null | wc -l | tr -d ' '
  else
    printf '0'
  fi
}

font_counts() { # stdin: setup.sh output -> "copied up-to-date missing" (empty if absent)
  sed -n 's/^.*: \([0-9][0-9]*\) copied, \([0-9][0-9]*\) already up-to-date, \([0-9][0-9]*\) missing$/\1 \2 \3/p' |
    tail -n 1
}

style_problem() { # <file>: print one problem line when the style frontmatter is invalid
  if [ ! -e "$1" ]; then
    printf 'missing'
    return
  fi
  if [ ! -r "$1" ]; then
    printf 'unreadable'
    return
  fi
  if [ ! -s "$1" ]; then
    printf 'empty'
    return
  fi
  awk '
    function trim(value) { gsub(/^[ \t\r]+|[ \t\r]+$/, "", value); return value }
    { line = $0; sub(/\r$/, "", line) }
    NR == 1 {
      if (line != "---") { bad = "first line must be ---"; exit }
      next
    }
    closed { next }
    line == "---" { closed = 1; next }
    {
      pos = index(line, ":")
      if (pos == 0) { next }
      key = trim(substr(line, 1, pos - 1))
      value = trim(substr(line, pos + 1))
      if (key == "name") { name_seen = 1; name = value }
      if (key == "description") { desc_seen = 1; desc = value }
    }
    END {
      if (bad != "") { print bad; exit }
      if (!closed) { print "frontmatter block has no closing --- line"; exit }
      if (!name_seen) { print "missing name: field"; exit }
      if (name == "") { print "empty name: field"; exit }
      if (!desc_seen) { print "missing description: field"; exit }
      if (desc == "") { print "empty description: field"; exit }
    }' "$1"
}

on_path() { # <dir> -> success when the directory is one of $PATH's entries
  local want entry
  want="$(canon "$1")"
  local IFS=:
  for entry in $PATH; do
    [ -n "$entry" ] || continue
    if [ "$(canon "$entry")" = "$want" ]; then
      return 0
    fi
  done
  return 1
}

sha_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -- "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 -- "$1" | cut -d' ' -f1
  else
    cksum -- "$1" | cut -d' ' -f1
  fi
}

# ── arguments ───────────────────────────────────────────────────────────────────────
[ -n "${HOME:-}" ] || die "HOME is not set" "export HOME=<your home directory>, then re-run scripts/install-from-source.sh"
prefix="$HOME/.local/bin"
do_build=1
do_fixtures=1
do_styles=1
do_fonts=1
check=0
dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix)
      [ $# -ge 2 ] || { printf '%s: missing value for --prefix\n' "$prog" >&2; usage >&2; exit 2; }
      prefix="$2"; shift 2 ;;
    --prefix=*) prefix="${1#--prefix=}"; shift ;;
    --no-build) do_build=0; shift ;;
    --no-fixtures) do_fixtures=0; shift ;;
    --no-styles) do_styles=0; shift ;;
    --no-fonts) do_fonts=0; shift ;;
    --check) check=1; shift ;;
    --dry-run) dry_run=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) printf '%s: unknown argument %s\n' "$prog" "$1" >&2; usage >&2; exit 2 ;;
  esac
done

[ -n "$prefix" ] || { printf '%s: empty --prefix\n' "$prog" >&2; exit 2; }
prefix="$(canon "$prefix")"
font_root="$(canon "$HOME/svg_grid/fontlib")"
fixtures_dst="$(canon "$HOME/svg_grid/fixtures")"
style_root="$(canon "$HOME/svg_grid/style")"
style_assembly_dst="$style_root/assembly/default.md"
style_draw_dst="$style_root/draw/default.md"

# ── --check: read-only verification, never builds, never writes ─────────────────────
if [ "$check" -eq 1 ]; then
  bad=0
  fail_item() {
    bad=$((bad + 1))
    printf 'FAIL: %s\n' "$1"
    shift
    for line in "$@"; do printf '  %s\n' "$line"; done
  }

  if [ ! -e "$prefix/svg_grid" ]; then
    fail_item "no binary at $prefix/svg_grid" \
      "why:  svg_grid is the command this installation is for; without it nothing runs" \
      "fix:  bash $self"
  elif [ ! -x "$prefix/svg_grid" ]; then
    fail_item "binary $prefix/svg_grid is not executable" "fix:  bash $self"
  elif [ ! -f "$main_bin" ]; then
    fail_item "no build artifact at $main_bin — cannot tell whether the installed binary is current" \
      "why:  --check never builds; it compares against the last release build" \
      "fix:  bash $self    (builds first, then installs)"
  elif [ "$(sha_of "$main_bin")" != "$(sha_of "$prefix/svg_grid")" ]; then
    fail_item "binary $prefix/svg_grid is stale (installed != build artifact $main_bin)" \
      "why:  src/ changed after the last install" \
      "fix:  bash $self"
  else
    printf 'OK: binary    %s  (== build artifact)\n' "$prefix/svg_grid"
  fi

  if [ "$do_fixtures" -eq 0 ]; then
    printf 'note: fixtures  skipped (--no-fixtures)\n'
  elif [ "$(count_svgs "$fixtures_dst")" -gt 0 ]; then
    printf 'OK: fixtures  %s files in %s\n' "$(count_svgs "$fixtures_dst")" "$fixtures_dst"
  else
    fail_item "no fixture corpus at $fixtures_dst" \
      "why:  svg_grid reads its built-in corpus from $HOME/svg_grid/fixtures" \
      "fix:  bash $self    (syncs tests/fixtures into $fixtures_dst)"
  fi

  if [ "$do_fonts" -eq 0 ]; then
    printf 'note: fonts     skipped (--no-fonts)\n'
  elif [ "$(count_faces "$font_root")" -gt 0 ]; then
    printf 'OK: fonts     %s faces in %s\n' "$(count_faces "$font_root")" "$font_root"
  else
    fail_item "no font library at $font_root" \
      "why:  Arial and Times New Roman are needed to render figures" \
      "fix:  bash $self    (runs fontlib/setup.sh)"
  fi

  if [ "$do_styles" -eq 0 ]; then
    printf 'note: styles    skipped (--no-styles)\n'
  else
    styles_bad=0
    for pair in "assembly:$style_assembly_dst" "draw:$style_draw_dst"; do
      style_kind="${pair%%:*}"
      style_file="${pair#*:}"
      style_issue="$(style_problem "$style_file")"
      if [ -z "$style_issue" ]; then
        continue
      fi
      styles_bad=1
      fail_item "default $style_kind style at $style_file is $style_issue" \
        "why:  svg_grid style reads $HOME/svg_grid/style/$style_kind/*.md with --- frontmatter" \
        "fix:  bash $self    (copies the default styles from docs/plot-style-examples/style1)"
    done
    [ "$styles_bad" -eq 1 ] || printf 'OK: styles    %s and %s\n' "$style_assembly_dst" "$style_draw_dst"
  fi

  [ "$bad" -eq 0 ] || exit 2
  exit 0
fi

# ── 1. build the one crate in release (src/convert is a module of it) ──────────────
if [ "$do_build" -eq 0 ]; then
  [ "$dry_run" -eq 0 ] || printf 'dry-run: would skip the build (--no-build)\n'
else
  command -v cargo >/dev/null 2>&1 ||
    die "cargo not found (needed to build the release binary)" \
      "install Rust (https://rustup.rs) or source ~/.cargo/env, then re-run scripts/install-from-source.sh"
  if [ "$dry_run" -eq 1 ]; then
    printf 'dry-run: would build svg_grid in %s (cargo build --release --offline; src/convert is part of the crate)\n' "$main_crate"
  else
    build_log=""
    if ! build_log="$(cd "$main_crate" && cargo build --release --offline 2>&1)"; then
      printf '%s\n' "$build_log" >&2
      die "build failed in $main_crate (cargo build --release --offline)" \
        "fix the compile errors above, then re-run scripts/install-from-source.sh"
    fi
  fi
fi

# The binary must exist before anything is copied (a dry run only prints the plan).
if [ "$dry_run" -eq 0 ] && [ ! -f "$main_bin" ]; then
  if [ "$do_build" -eq 1 ]; then
    die "the build produced no binary at $main_bin" "run cargo build --release --offline in $repo_root and re-run scripts/install-from-source.sh"
  fi
  die "no release binary at $main_bin (--no-build)" "drop --no-build so scripts/install-from-source.sh builds it"
fi

# ── 2. install the one binary (and drop a stale svg_grid_convert) ────────────────────
stale_line=""
if [ "$dry_run" -eq 1 ]; then
  printf 'dry-run: would install svg_grid -> %s/svg_grid\n' "$prefix"
  if [ -e "$prefix/$stale_convert" ]; then
    printf 'dry-run: would remove the stale %s/%s (the converter is compiled into svg_grid)\n' \
      "$prefix" "$stale_convert"
  fi
else
  mkdir -p -- "$prefix" ||
    die "cannot create the install directory $prefix" "pass a writable --prefix, or create $prefix yourself"
  cp -f -- "$main_bin" "$prefix/svg_grid" ||
    die "cannot copy $main_bin into $prefix" "check that $prefix is writable and not read-only"
  chmod 0755 "$prefix/svg_grid" ||
    die "cannot make $prefix/svg_grid executable" "check the permissions of $prefix"
  if [ -e "$prefix/$stale_convert" ]; then
    rm -f -- "$prefix/$stale_convert" ||
      die "cannot remove the stale $prefix/$stale_convert" "remove it yourself, then re-run scripts/install-from-source.sh"
    stale_line="removed stale: $prefix/$stale_convert (svg_grid convert replaces it)"
  fi
fi

# ── 3. fixture corpus (the data root `doctor` reads by default) ─────────────────────
fixtures_line=""
if [ "$do_fixtures" -eq 0 ]; then
  [ "$dry_run" -eq 0 ] || printf 'dry-run: would skip the fixture step (--no-fixtures)\n'
  fixtures_line="fixtures: skipped (--no-fixtures)"
else
  [ -d "$fixtures_src" ] ||
    die "fixture step: $fixtures_src is missing" "restore tests/fixtures (it is tracked in git)"
  command -v rsync >/dev/null 2>&1 ||
    die "rsync not found (needed to install the fixture corpus)" \
      "install rsync (Debian/Ubuntu: apt-get install rsync), then re-run scripts/install-from-source.sh"
  if [ "$dry_run" -eq 1 ]; then
    printf 'dry-run: would sync %s files from %s -> %s (rsync -a --delete)\n' \
      "$(count_svgs "$fixtures_src")" "$fixtures_src" "$fixtures_dst"
  else
    mkdir -p -- "$fixtures_dst" ||
      die "cannot create the fixture directory $fixtures_dst" "check that $HOME/svg_grid is writable"
    rsync -a --delete -- "$fixtures_src/" "$fixtures_dst/" ||
      die "fixture step: cannot sync $fixtures_src into $fixtures_dst" \
        "check that $HOME/svg_grid is writable and rsync is complete"
  fi
  fixtures_line="fixtures: $(count_svgs "$fixtures_dst") files in $fixtures_dst"
fi

# ── 4. font library (the data root svg_grid reads by default) ───────────────────────
font_line=""
if [ "$do_fonts" -eq 0 ]; then
  [ "$dry_run" -eq 0 ] || printf 'dry-run: would skip the font step (--no-fonts)\n'
  font_line="fonts: skipped (--no-fonts)"
else
  [ -f "$font_script" ] ||
    die "font step: $font_script is missing" "restore fontlib/setup.sh (it is tracked in git)"
  font_args=(--dir "$font_root")
  if [ "$dry_run" -eq 1 ]; then
    font_args+=(--dry-run)
  fi
  font_log=""
  if ! font_log="$(bash "$font_script" "${font_args[@]}" 2>&1)"; then
    printf '%s\n' "$font_log" >&2
    if [ "$dry_run" -eq 1 ]; then
      die "font step: the font library would stay incomplete (faces listed above)" \
        "install Arial and Times New Roman (Debian/Ubuntu: ttf-mscorefonts-installer), then re-run scripts/install-from-source.sh"
    fi
    die "font step: could not fill $font_root (faces listed above)" \
      "install Arial and Times New Roman (Debian/Ubuntu: ttf-mscorefonts-installer), then re-run scripts/install-from-source.sh"
  fi
  counts="$(printf '%s\n' "$font_log" | font_counts)"
  if [ -n "$counts" ]; then
    read -r copied up_to_date missing <<<"$counts"
  else
    copied="0"; up_to_date="$(count_faces "$font_root")"; missing="0"
  fi
  faces="$(count_faces "$font_root")"
  if [ "$dry_run" -eq 1 ]; then
    printf 'dry-run: fontlib %s would hold %s faces (would copy %s, already up-to-date %s, missing %s)\n' \
      "$font_root" "$((faces + copied))" "$copied" "$up_to_date" "$missing"
  fi
  font_line="fonts: $faces faces in $font_root (copied $copied, already up-to-date $up_to_date)"
fi

# ── 5. default styles (the read-live prompts under <data root>/style) ───────────────
styles_line=""
if [ "$do_styles" -eq 0 ]; then
  [ "$dry_run" -eq 0 ] || printf 'dry-run: would skip the default style step (--no-styles)\n'
  styles_line="styles: skipped (--no-styles)"
else
  [ -f "$style_assembly_src" ] && [ -f "$style_draw_src" ] ||
    die "style step: $style_src_dir/default-assembly.md or default-draw.md is missing" \
      "restore docs/plot-style-examples/style1 (it is tracked in git)"
  if [ "$dry_run" -eq 1 ]; then
    printf 'dry-run: would copy %s -> %s and %s -> %s\n' \
      "$style_assembly_src" "$style_assembly_dst" "$style_draw_src" "$style_draw_dst"
  else
    mkdir -p -- "$style_root/assembly" "$style_root/draw" ||
      die "cannot create the style directory $style_root" "check that $HOME/svg_grid is writable"
    cp -f -- "$style_assembly_src" "$style_assembly_dst" ||
      die "style step: cannot copy $style_assembly_src into $style_assembly_dst" \
        "check that $HOME/svg_grid/style is writable"
    cp -f -- "$style_draw_src" "$style_draw_dst" ||
      die "style step: cannot copy $style_draw_src into $style_draw_dst" \
        "check that $HOME/svg_grid/style is writable"
  fi
  styles_line="styles: default styles in $style_root (assembly/default.md, draw/default.md)"
fi

# ── 6. report ────────────────────────────────────────────────────────────────────────
if on_path "$prefix"; then
  path_line="PATH: $prefix is on PATH"
else
  path_line="PATH: $prefix is not on PATH - add it with: export PATH=\"$prefix:\$PATH\""
fi

if [ "$dry_run" -eq 1 ]; then
  printf '%s\n' "$path_line"
  exit 0
fi
version="$("$prefix/svg_grid" --version)" ||
  die "the installed binary does not run: $prefix/svg_grid" "check it with: $prefix/svg_grid --version"
printf '%s\n' "$version"
printf 'installed: %s (svg_grid)\n' "$prefix"
if [ -n "$stale_line" ]; then
  printf '%s\n' "$stale_line"
fi
printf '%s\n' "$fixtures_line"
printf '%s\n' "$font_line"
printf '%s\n' "$styles_line"
printf '%s\n' "$path_line"
