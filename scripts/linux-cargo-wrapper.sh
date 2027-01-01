#!/usr/bin/env bash
# Cargo shim for Bern-generated glue: pin Bern crates to the CLI version,
# point generated GTK apps at the vendored bern-gtk (LazyGrid/LazyRow dispose fix),
# and patch the generated Android runtime and prerelease-aware versionCode.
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

patch_android_project() {
  local manifest="$1"
  case "${manifest//\\//}" in
    *target/bern/android/glue/Cargo.toml) ;;
    *) return 0 ;;
  esac
  local glue_dir project_dir runtime gradle python
  glue_dir="$(cd "$(dirname "$manifest")" && pwd)"
  project_dir="$glue_dir/../project"
  runtime="$project_dir/app/src/main/kotlin/dev/bern/runtime/BernRuntime.kt"
  gradle="$project_dir/app/build.gradle.kts"
  if [ ! -f "$runtime" ]; then
    return 0
  fi
  python=""
  for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1; then
      python="$candidate"
      break
    fi
  done
  if [ -z "$python" ]; then
    echo "error: python is required to patch the generated Android runtime" >&2
    exit 1
  fi
  "$python" "$REPO_ROOT/scripts/patch-android-runtime.py" "$runtime"
  if [ -f "$gradle" ]; then
    "$python" "$REPO_ROOT/scripts/patch-android-version.py" "$gradle"
  fi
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
      patch_android_project "$MANIFEST"
    fi
    ;;
esac

exec "$REAL" "$@"
