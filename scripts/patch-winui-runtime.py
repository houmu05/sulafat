#!/usr/bin/env python3
"""Give Bern's generated WinUI popovers rounded, frosted surfaces.

Bern 0.7.4 builds an explicit FlyoutPresenter style from PresenterTheme().
That helper looks for DefaultFlyoutPresenterStyle in
Application.Resources.HasKey(), which does not search merged theme
dictionaries, so the style loses WinUI's implicit rounded presenter and the
system XAML backend draws square popovers. MenuFlyoutPresenter templates ignore
Control.CornerRadius in this system XAML runtime, so the player's now-playing
menus use PopoverButton (FlyoutPresenter) instead of Menu.

MakePopover() on the system XAML backend also prefers the opaque palette role
surface.raised for material popovers whenever a runtime palette exists. The
player removes its PopoverButton background override, so MakePopover takes the
material path; this patch sets the presenter background to a translucent
surface.raised colour (alpha 204) because the system XAML InAppAcrylic brush
fell back to an opaque palette brush in this runtime. Rows inside the popover
draw no resting background of their own.

The patch is applied before the C++ step of every `bern` Windows build (see
scripts/windows-cargo-shim.rs). Bern rewrites the runtime from its embedded
templates on each build, so the patch is re-applied every time. The precompiled
header fingerprint line in build.bat gets a fixed suffix as well: the first
patched build recompiles the PCH once, later builds reuse it.
"""

import re
import sys
from pathlib import Path

MARKER = "// lilt: rounded flyout presenter"

ANCHOR = """        if (auto value = lookup(border)) {
            style.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), value));
        } else if (!kWinUI && border) {
            style.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), RoleBrush("control.border", dark)));
        }
"""

PATCHED = ANCHOR + """        // lilt: rounded flyout presenter
        if (kind == L"FlyoutPresenter") {
            style.Setters().Append(xaml::Setter(controls::Control::CornerRadiusProperty(), winrt::box_value(xaml::CornerRadius{12.0, 12.0, 12.0, 12.0})));
        }
"""

FEATURES_MARKER = "// lilt: translucent popover material"

FEATURES_ANCHOR = """#else
                if (hasRuntimePalette) {
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), RoleBrush("surface.raised", dark)));
                    look.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), RoleBrush("control.border", dark)));
                } else if (auto acrylic = InAppAcrylic(dark)) {
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), acrylic));
                } else {
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), RoleBrush("surface.raised", dark)));
                    look.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), RoleBrush("control.border", dark)));
                }
#endif"""

FEATURES_PATCHED = """#else
                // lilt: translucent popover material
                {
                    auto tint = ColorOf(ctx.win, dark, Paint{"surface.raised"});
                    tint.A = 204;
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), media::SolidColorBrush(tint)));
                    look.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), RoleBrush("control.border", dark)));
                }
#endif"""

# Bump whenever the patched runtime content changes so the generated PCH is
# rebuilt once on the next build.
PCH_MARKER = "-lilt-translucent-popovers"


def patch_one(path: Path, anchor: str, patched: str, marker: str, label: str) -> bool:
    if not path.is_file():
        print(f"error: generated runtime not found at {path}", file=sys.stderr)
        return False
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    if marker in text:
        return True
    if anchor not in text:
        print(
            f"error: {path.name} anchor for {label} not found (Bern templates changed?); "
            "update scripts/patch-winui-runtime.py",
            file=sys.stderr,
        )
        return False
    patched_text = text.replace(anchor, patched, 1)
    path.write_text(patched_text, encoding="utf-8", newline="\n")
    print(f"patched {path} ({label})")
    return True


def patch_runtime(app: Path) -> bool:
    runtime = app / "runtime"
    if not patch_one(
        runtime / "bern_ui_widgets.inl",
        ANCHOR,
        PATCHED,
        MARKER,
        "rounded popover presenters",
    ):
        return False
    features = runtime / "bern_ui_features.inl"
    if not features.is_file():
        print(f"error: generated runtime not found at {features}", file=sys.stderr)
        return False
    count = features.read_text(encoding="utf-8").replace("\r\n", "\n").count(FEATURES_ANCHOR)
    if FEATURES_MARKER not in features.read_text(encoding="utf-8") and count != 1:
        print(
            f"error: expected one MakePopover material anchor in {features.name}, found {count}",
            file=sys.stderr,
        )
        return False
    return patch_one(
        features,
        FEATURES_ANCHOR,
        FEATURES_PATCHED,
        FEATURES_MARKER,
        "frosted popover material",
    )


def patch_pch_key(app: Path) -> bool:
    build = app / "build.bat"
    if not build.is_file():
        return True
    text = build.read_text(encoding="utf-8")
    newline = "\r\n" if "\r\n" in text else "\n"
    match = re.search(r'(?m)^set "KEY=(.*)"$', text)
    if not match:
        print("warning: no PCH KEY line in generated build.bat", file=sys.stderr)
        return True
    if PCH_MARKER in match.group(1):
        return True
    replacement = f'set "KEY={match.group(1)}{PCH_MARKER}"'
    text = text[: match.start()] + replacement + text[match.end() :]
    build.write_text(text, encoding="utf-8", newline=newline)
    if newline == "\n":
        print(f"patched {build} (PCH key)")
    else:
        print(f"patched {build.name} (PCH key)")
    return True


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: patch-winui-runtime.py <generated app directory>", file=sys.stderr)
        return 2
    app = Path(sys.argv[1])
    if app.is_file():
        app = app.parent.parent
    if not app.is_dir():
        print(f"error: generated app directory not found: {app}", file=sys.stderr)
        return 1
    if not patch_runtime(app):
        return 1
    if not patch_pch_key(app):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
