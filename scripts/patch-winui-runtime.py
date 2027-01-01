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

It also fixes a use-after-free in Bern 0.7.4's generated image decode pool:
ReleaseSlotLocked keeps a `std::deque` iterator (`best`) across `waiters.erase`
calls. Erasing a stale waiter in the middle of the deque invalidates that
iterator, so the later `next->granted.store(...)` dereferences freed memory.
The patch selects the next waiter by index only; the waiter it inspects is a
`shared_ptr` copy that stays alive across deque erasures, `next` takes
ownership by moving the shared_ptr out, and cancelled waiters are copied into
the caller's vector before the erase. Every patch is fail-closed: an anchor
must match exactly once, and a runtime that already carries a marker must
still match the complete patched body.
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

DECODE_POOL_MARKER = "// lilt: decode pool index selection"

DECODE_POOL_ANCHOR = """inline void ReleaseSlotLocked(State& state, std::shared_ptr<DecodeGateSignal>& next, std::vector<std::shared_ptr<DecodeGateSignal>>& cancelled) {
    auto best = state.waiters.end();
    for (auto it = state.waiters.begin(); it != state.waiters.end();) {
        auto const& sig = *it;
        if (!sig || (sig->ticket && sig->ticket->Stale())) {
            if (sig) cancelled.push_back(sig);
            it = state.waiters.erase(it);
            continue;
        }
        if (best == state.waiters.end() || (sig->highPriority && !(*best)->highPriority)) {
            best = it;
            if (sig->highPriority) break;
        }
        ++it;
    }
    if (best != state.waiters.end()) {
        next = std::move(*best);
        state.waiters.erase(best);
        next->granted.store(true, std::memory_order_release);
        return;
    }
    if (state.active > 0) --state.active;
}
"""

DECODE_POOL_PATCHED = """inline void ReleaseSlotLocked(State& state, std::shared_ptr<DecodeGateSignal>& next, std::vector<std::shared_ptr<DecodeGateSignal>>& cancelled) {
    // lilt: decode pool index selection
    bool hasBest = false;
    size_t best = 0;
    for (size_t index = 0; index < state.waiters.size();) {
        // Keep the inspected waiter alive across deque erases; `best` is only
        // an index, never an iterator or reference into the deque.
        auto sig = state.waiters[index];
        if (!sig || (sig->ticket && sig->ticket->Stale())) {
            if (sig) cancelled.push_back(std::move(sig));
            state.waiters.erase(state.waiters.begin() + static_cast<std::ptrdiff_t>(index));
            continue;
        }
        if (!hasBest || (sig->highPriority && !state.waiters[best]->highPriority)) {
            hasBest = true;
            best = index;
            if (sig->highPriority) break;
        }
        ++index;
    }
    if (hasBest) {
        next = std::move(state.waiters[best]);
        state.waiters.erase(state.waiters.begin() + static_cast<std::ptrdiff_t>(best));
        next->granted.store(true, std::memory_order_release);
        return;
    }
    if (state.active > 0) --state.active;
}
"""

# Bump whenever the patched runtime content changes so the generated PCH is
# rebuilt once on the next build.
PCH_MARKER = "-lilt-decodepool-shared-owner"


def patch_one(path: Path, anchor: str, patched: str, marker: str, label: str) -> bool:
    if not path.is_file():
        print(f"error: generated runtime not found at {path}", file=sys.stderr)
        return False
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    if marker in text:
        # The marker is only trustworthy together with the exact patched body.
        # A newer Bern template or a manual edit that leaves the marker behind
        # must fail the build instead of being silently accepted.
        if text.count(patched) != 1:
            print(
                f"error: {path.name} contains marker {marker!r} for {label}, but the "
                "expected patched body is missing or changed; update "
                "scripts/patch-winui-runtime.py (and bump PCH_MARKER) or regenerate "
                "the runtime",
                file=sys.stderr,
            )
            return False
        return True
    count = text.count(anchor)
    if count == 0:
        print(
            f"error: {path.name} anchor for {label} not found (Bern templates changed?); "
            "update scripts/patch-winui-runtime.py",
            file=sys.stderr,
        )
        return False
    if count != 1:
        print(
            f"error: {path.name} anchor for {label} occurs {count} times; refusing to "
            "patch an ambiguous location",
            file=sys.stderr,
        )
        return False
    patched_text = text.replace(anchor, patched, 1)
    if patched_text.count(patched) != 1 or patched_text.count(marker) != 1:
        print(
            f"error: {path.name} {label} patch post-check failed; refusing to write",
            file=sys.stderr,
        )
        return False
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
    if not patch_one(
        runtime / "bern_ui_widgets.inl",
        DECODE_POOL_ANCHOR,
        DECODE_POOL_PATCHED,
        DECODE_POOL_MARKER,
        "decode pool waiter selection",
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
