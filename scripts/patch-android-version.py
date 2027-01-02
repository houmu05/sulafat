#!/usr/bin/env python3
"""Give Sulafat's generated Android project a prerelease-aware versionCode.

Bern 0.7.4 derives versionCode from only the numeric part of the version:
`0.4.2-alpha.3`, `0.4.2-beta1` and `0.4.2` all become 402. Android therefore
cannot tell prereleases apart, and an APK with the same (or a lower) code can
be rejected as a downgrade. This patch runs after Bern generates the Android
project and before Gradle reads `app/build.gradle.kts` (see
scripts/linux-cargo-wrapper.sh and the Android CI job).

Scheme: major * 10_000_000 + minor * 100_000 + patch * 1_000 + release rank.

    alpha.N      100 + N     (N capped at 99)
    beta.N       200 + N
    rc.N         300 + N
    other pre    500 + N
    stable       900

Examples: 0.4.2-alpha.3 -> 402103, 0.4.2-beta1 -> 402201,
0.4.2-rc.1 -> 402301, 0.4.2 -> 402900, 0.4.3-alpha.1 -> 403101,
    0.4.3-alpha.2 -> 403102, 0.4.3-beta.1 -> 403201.
This ordering stays below Android's 2_100_000_000 limit for practical
versions. Pass --check to verify an already patched file without writing it.
"""

import re
import sys
from pathlib import Path

MARKER = "// lilt: prerelease-aware versionCode"
MAX_VERSION_CODE = 2_100_000_000

VERSION_NAME_RE = re.compile(r'^[ \t]*versionName = "(?P<version>[^"]+)"[ \t]*$', re.MULTILINE)
VERSION_CODE_RE = re.compile(r'^(?P<indent>[ \t]*)versionCode = (?P<code>[0-9]+)[ \t]*$')


def version_code(version: str) -> int:
    without_build = version.split("+", 1)[0]
    core, separator, pre = without_build.partition("-")
    fields = core.split(".")
    if len(fields) > 3 or any(not field.isdigit() for field in fields):
        raise ValueError(f"unsupported version: {version!r}")
    fields += ["0"] * (3 - len(fields))
    major, minor, patch = (int(field) for field in fields)
    if minor > 99 or patch > 99:
        raise ValueError(f"minor and patch must be at most 99: {version!r}")
    base = major * 10_000_000 + minor * 100_000 + patch * 1_000
    if not separator:
        rank = 900
    else:
        tokens = pre.split(".")
        match = re.fullmatch(r"([A-Za-z]+)([0-9]*)", tokens[0]) if tokens else None
        if match is None:
            raise ValueError(f"unsupported prerelease: {version!r}")
        kind = match.group(1).lower()
        number = int(match.group(2)) if match.group(2) else 0
        if number == 0 and len(tokens) > 1 and tokens[1].isdigit():
            number = int(tokens[1])
        tier = {"alpha": 100, "beta": 200, "rc": 300}.get(kind, 500)
        rank = tier + min(number, 99)
    code = base + rank
    if code > MAX_VERSION_CODE:
        raise ValueError(f"versionCode {code} exceeds Android's {MAX_VERSION_CODE}: {version!r}")
    return code


def patch_text(text: str) -> tuple[str, str, int]:
    names = list(VERSION_NAME_RE.finditer(text))
    if len(names) != 1:
        raise ValueError("expected exactly one `versionName = \"...\"` line")
    version = names[0].group("version")
    code = version_code(version)

    lines = text.split("\n")
    trailing_newline = lines and lines[-1] == ""
    if trailing_newline:
        lines = lines[:-1]
    patched: list[str] = []
    seen_code = False
    for line in lines:
        match = VERSION_CODE_RE.match(line)
        if match is None:
            patched.append(line)
            continue
        if seen_code:
            raise ValueError("expected exactly one `versionCode = ...` line")
        seen_code = True
        indent = match.group("indent")
        if patched and patched[-1].strip() == MARKER:
            patched.pop()
        patched.append(f"{indent}{MARKER}")
        patched.append(f"{indent}versionCode = {code}")
    if not seen_code:
        raise ValueError("`versionCode = ...` line was not found")
    result = "\n".join(patched)
    if trailing_newline:
        result += "\n"
    return result, version, code


def check_text(text: str) -> tuple[str, int]:
    patched, version, code = patch_text(text)
    if patched != text:
        raise ValueError("build.gradle.kts is missing the prerelease-aware versionCode patch")
    return version, code


def main(argv: list[str]) -> int:
    args = list(argv[1:])
    check = False
    if args and args[0] == "--check":
        check = True
        args = args[1:]
    if len(args) != 1:
        print("usage: patch-android-version.py [--check] <build.gradle.kts>", file=sys.stderr)
        return 2
    path = Path(args[0])
    try:
        text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
        if check:
            version, code = check_text(text)
            print(f"checked {path}: {version} -> versionCode {code}")
        else:
            patched, version, code = patch_text(text)
            if patched != text:
                path.write_text(patched, encoding="utf-8", newline="\n")
            print(f"patched {path}: {version} -> versionCode {code}")
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
