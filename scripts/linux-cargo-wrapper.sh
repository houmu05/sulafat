#!/usr/bin/env bash
# Cargo shim for Bern-generated glue: pin Bern crates to the CLI version and
# point generated GTK apps at the vendored bern-gtk (LazyGrid/LazyRow dispose fix).
set -euo pipefail

SCRIPT_PATH="$(readlink -f "${BASH_SOURCE[0]}" 2>/dev/null || printf '%s' "${BASH_SOURCE[0]}")"
REPO_ROOT="$(cd "$(dirname "$SCRIPT_PATH")/.." && pwd)"
VENDOR="$REPO_ROOT/lilt/vendor/bern-gtk"

REAL="${LILT_REAL_CARGO:-}"
if [ -z "$REAL" ]; then
  old_ifs="$IFS"
  IFS=:
  for dir in $PATH; do
    candidate="$dir/cargo"
    if [ -x "$candidate" ]; then
      resolved="$(readlink -f "$candidate" 2>/dev/null || printf '%s' "$candidate")"
      if [ "$resolved" != "$SCRIPT_PATH" ]; then
        REAL="$candidate"
        break
      fi
    fi
  done
  IFS="$old_ifs"
fi
if [ -z "$REAL" ]; then
  echo "error: could not locate the real cargo; set LILT_REAL_CARGO" >&2
  exit 1
fi

MANIFEST=""
prev=""
for arg in "$@"; do
  case "$arg" in
    --manifest-path=*) MANIFEST="${arg#--manifest-path=}" ;;
  esac
  if [ "$prev" = "--manifest-path" ]; then MANIFEST="$arg"; fi
  prev="$arg"
done
if [ -z "$MANIFEST" ]; then MANIFEST="$PWD/Cargo.toml"; fi

# Bern's modules::configure re-serializes every generated manifest with
# toml::to_string_pretty, so bern-gtk appears as a [dependencies.bern-gtk]
# table, not a `bern-gtk = ...` line. Match both layouts.
has_bern_gtk() {
  grep -Eq '^(\[dependencies\.bern-gtk\]|bern-gtk[[:space:]]*=)' "$1"
}

case "$MANIFEST" in
  */target/bern/*|target/bern/*)
    if [ -f "$MANIFEST" ]; then
      sed -i 's/\^0\.7\.1/=0.7.1/g; s/"0\.7\.1"/"=0.7.1"/g' "$MANIFEST"
      if has_bern_gtk "$MANIFEST" && ! grep -q '^\[patch\.crates-io\]' "$MANIFEST"; then
        if [ ! -f "$VENDOR/Cargo.toml" ]; then
          echo "error: vendored bern-gtk not found at $VENDOR" >&2
          exit 1
        fi
        printf '\n[patch.crates-io]\nbern-gtk = { path = "%s" }\n' "$VENDOR" >> "$MANIFEST"
      fi
    fi
    ;;
esac

exec "$REAL" "$@"
