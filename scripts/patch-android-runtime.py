#!/usr/bin/env python3
"""Patch Bern's generated Android runtime for Sulafat.

Bern 0.7.4 always creates a brand-new document for the exported root, so
exporting a `Sulafat Downloads` folder on every download would produce
`Sulafat Downloads (2)`, `(3)`, ... instead of adding files to the same
folder. This patch is applied after Bern generates the Android project and
before Gradle compiles it (see scripts/linux-cargo-wrapper.sh).

The second patch drops Bern's automatic top app bar for the primary Android
window (the behaviour `chrome: unified` opts into on other platforms, which
the UI collector cannot set per target): each Sulafat page already carries
its own title on the shared canvas, so the platform title bar only repeated
the window name and added a strip in the wrong colour. Sheets, dialogs and
windows that explicitly provide a title, back action or toolbar keep their
bar unchanged.

The third patch gives the generated `Menu` and `PopoverButton` surfaces the
same 14 dp rounded corners as the rest of the interface. Material 3's default
menu shape is only 4 dp, which reads as a square next to the 14-16 dp cards,
and the popover follows the same shape.

The fourth patch folds the legacy `Sulafat Downloads` folder (used by builds
before the folder was renamed to `Sulafat Download`) into `Sulafat Download`
when that folder is exported: files move into the existing folder, colliding
names are numbered, and the old folder is deleted once it is empty. This
keeps one download folder on devices that upgrade from an older build.
"""

import sys
from pathlib import Path

MARKER = "// lilt: reuse existing export folder"

LEGACY_MARKER = "// lilt: merge legacy export folder"

TOP_BAR_MARKER = "// lilt: phone pages carry their own title on the canvas"

VIEWS_MENU_MARKER = "// lilt: rounded menu surface"
POPOVER_MARKER = "// lilt: rounded popover surface"
ALPHA_MARKER = "// lilt: translucent popover container"

VIEWS_MENU_OLD = "            DropdownMenu(expanded = showing, onDismissRequest = { expanded = false }) {"
VIEWS_MENU_NEW = (
    "            // lilt: rounded menu surface\n"
    "            DropdownMenu(expanded = showing, onDismissRequest = { expanded = false }, shape = RoundedCornerShape(14.dp)) {"
)

POPOVER_SURFACE_OLD = "                            shape = MenuDefaults.shape,"
POPOVER_SURFACE_NEW = (
    "                            // lilt: rounded popover surface\n"
    "                            shape = RoundedCornerShape(14.dp),"
)

POPOVER_DROPDOWN_OLD = (
    "                DropdownMenu(\n"
    "                    expanded = showing, onDismissRequest = { show(false) },\n"
    "                    containerColor = containerColor,\n"
)
POPOVER_DROPDOWN_NEW = (
    "                // lilt: rounded popover surface\n"
    "                DropdownMenu(\n"
    "                    expanded = showing, onDismissRequest = { show(false) },\n"
    "                    shape = RoundedCornerShape(14.dp),\n"
    "                    containerColor = containerColor,\n"
)

VIEWS_ALPHA_OLD = "            DropdownMenu(expanded = showing, onDismissRequest = { expanded = false }, shape = RoundedCornerShape(14.dp)) {"
VIEWS_ALPHA_NEW = (
    "            // lilt: translucent popover container\n"
    "            DropdownMenu(expanded = showing, onDismissRequest = { expanded = false }, shape = RoundedCornerShape(14.dp), containerColor = MaterialTheme.colorScheme.surfaceContainer.copy(alpha = 0.88f)) {"
)

POPOVER_COLOR_OLD = "            val containerColor = style?.base?.background?.let(palette::color) ?: MaterialTheme.colorScheme.surfaceContainer\n"
POPOVER_COLOR_NEW = (
    "            // lilt: translucent popover container\n"
    "            val containerColor = style?.base?.background?.let(palette::color) ?: MaterialTheme.colorScheme.surfaceContainer.copy(alpha = 0.88f)\n"
)

TOP_BAR_OLD = """                val bar = !unified || sheet || titled != null || back != null ||
                    chrome.any { it.leading != null || it.actions != null }
"""

TOP_BAR_NEW = """                // lilt: phone pages carry their own title on the canvas
                val bar = sheet || titled != null || back != null ||
                    chrome.any { it.leading != null || it.actions != null }
"""

OLD = """    private fun exportPath(source: File, tree: Uri): Uri {
        require(!java.nio.file.Files.isSymbolicLink(source.toPath())) { "Symbolic links cannot be exported" }
        require(source.isFile || source.isDirectory) { "The file to export no longer exists" }
        val parent = rootDocument(tree)
        val root = createDocument(parent.uri, source.name, source.isDirectory)
        try {
            fun copy(file: File, target: Uri, depth: Int) {
                require(!java.nio.file.Files.isSymbolicLink(file.toPath())) { "Symbolic links cannot be exported" }
                check(depth < 128) { "The folder nesting is too deep" }
                if (file.isDirectory) {
                    val entries = file.listFiles() ?: error("Cannot read ${file.name}")
                    for (child in entries) copy(child, createDocument(target, child.name, child.isDirectory), depth + 1)
                } else {
                    val output = documents.openOutputStream(target, "w") ?: error("Cannot write ${file.name}")
                    output.use { write -> file.inputStream().use { read -> read.copyTo(write, 128 * 1024) } }
                }
            }
            copy(source, root, 0)
            return root
        } catch (error: Exception) {
            runCatching { android.provider.DocumentsContract.deleteDocument(documents, root) }
            throw error
        }
    }
"""

NEW = """    private fun exportPath(source: File, tree: Uri): Uri {
        require(!java.nio.file.Files.isSymbolicLink(source.toPath())) { "Symbolic links cannot be exported" }
        require(source.isFile || source.isDirectory) { "The file to export no longer exists" }
        val parent = rootDocument(tree)
        // lilt: reuse existing export folder
        fun childTarget(parentUri: Uri, name: String, directory: Boolean): Uri {
            if (directory) {
                val safe = safeName(name)
                children(parentUri).firstOrNull { it.directory && it.name == safe }?.let { return it.uri }
            }
            return createDocument(parentUri, name, directory)
        }
        val existingRoot = if (source.isDirectory) {
            children(parent.uri).firstOrNull { it.directory && it.name == safeName(source.name) }
        } else null
        val root = existingRoot?.uri ?: createDocument(parent.uri, source.name, source.isDirectory)
        try {
            fun copy(file: File, target: Uri, depth: Int) {
                require(!java.nio.file.Files.isSymbolicLink(file.toPath())) { "Symbolic links cannot be exported" }
                check(depth < 128) { "The folder nesting is too deep" }
                if (file.isDirectory) {
                    val entries = file.listFiles() ?: error("Cannot read ${file.name}")
                    for (child in entries) copy(child, childTarget(target, child.name, child.isDirectory), depth + 1)
                } else {
                    val output = documents.openOutputStream(target, "w") ?: error("Cannot write ${file.name}")
                    output.use { write -> file.inputStream().use { read -> read.copyTo(write, 128 * 1024) } }
                }
            }
            copy(source, root, 0)
            return root
        } catch (error: Exception) {
            if (existingRoot == null) runCatching { android.provider.DocumentsContract.deleteDocument(documents, root) }
            throw error
        }
    }
"""

LEGACY_ANCHOR = """        val root = existingRoot?.uri ?: createDocument(parent.uri, source.name, source.isDirectory)
"""

LEGACY_NEW = LEGACY_ANCHOR + """        // lilt: merge legacy export folder
        if (source.isDirectory && safeName(source.name) == "Sulafat Download") {
            val legacy = children(parent.uri).firstOrNull { it.directory && it.name == "Sulafat Downloads" }
            if (legacy != null) {
                val names = children(root).map { it.name }.toMutableSet()
                for (child in children(legacy.uri)) {
                    if (child.directory) continue
                    var name = child.name
                    if (name in names) {
                        name = (0..100_000).asSequence()
                            .map { numbered(safeName(child.name), it, false) }
                            .firstOrNull { it !in names } ?: continue
                        runCatching { android.provider.DocumentsContract.renameDocument(documents, child.uri, name) }
                    }
                    runCatching {
                        android.provider.DocumentsContract.moveDocument(documents, child.uri, legacy.uri, root)
                    }.onSuccess { names.add(name) }
                }
                if (children(legacy.uri).isEmpty()) {
                    runCatching { android.provider.DocumentsContract.deleteDocument(documents, legacy.uri) }
                }
            }
        }
"""


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: patch-android-runtime.py <BernRuntime.kt>", file=sys.stderr)
        return 2
    path = Path(sys.argv[1])
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    changed = False
    if MARKER not in text or "childTarget(parentUri" not in text:
        if OLD not in text:
            print(
                "error: BernRuntime.kt anchor for exportPath patch was not found "
                "(Bern template changed?)",
                file=sys.stderr,
            )
            return 1
        patched = text.replace(OLD, NEW, 1)
        if MARKER not in patched:
            print("error: exportPath patch did not apply", file=sys.stderr)
            return 1
        text = patched
        changed = True
    if LEGACY_MARKER not in text:
        if LEGACY_ANCHOR not in text:
            print(
                "error: BernRuntime.kt anchor for the legacy download-folder migration "
                "was not found (Bern template changed?)",
                file=sys.stderr,
            )
            return 1
        patched = text.replace(LEGACY_ANCHOR, LEGACY_NEW, 1)
        if LEGACY_MARKER not in patched:
            print("error: legacy download-folder migration patch did not apply", file=sys.stderr)
            return 1
        text = patched
        changed = True
    if TOP_BAR_MARKER not in text:
        if TOP_BAR_OLD not in text:
            print(
                "error: BernRuntime.kt anchor for the top-bar patch was not found "
                "(Bern template changed?)",
                file=sys.stderr,
            )
            return 1
        patched = text.replace(TOP_BAR_OLD, TOP_BAR_NEW, 1)
        if TOP_BAR_MARKER not in patched:
            print("error: top-bar patch did not apply", file=sys.stderr)
            return 1
        text = patched
        changed = True
    views_path = path.with_name("BernViews.kt")
    if views_path.is_file():
        views = views_path.read_text(encoding="utf-8").replace("\r\n", "\n")
        if VIEWS_MENU_MARKER not in views:
            if VIEWS_MENU_OLD not in views:
                print(
                    "error: BernViews.kt anchor for the menu surface patch was not found (Bern template changed?)",
                    file=sys.stderr,
                )
                return 1
            views = views.replace(VIEWS_MENU_OLD, VIEWS_MENU_NEW, 1)
            views_path.write_text(views, encoding="utf-8", newline="\n")
            changed = True
        if ALPHA_MARKER not in views:
            if VIEWS_ALPHA_OLD not in views:
                print(
                    "error: BernViews.kt anchor for the translucent menu patch was not found (Bern template changed?)",
                    file=sys.stderr,
                )
                return 1
            views = views.replace(VIEWS_ALPHA_OLD, VIEWS_ALPHA_NEW, 1)
            views_path.write_text(views, encoding="utf-8", newline="\n")
            changed = True
    features_path = path.with_name("BernFeatures.kt")
    if features_path.is_file():
        features = features_path.read_text(encoding="utf-8").replace("\r\n", "\n")
        features_changed = False
        if POPOVER_MARKER not in features:
            if POPOVER_SURFACE_OLD not in features or POPOVER_DROPDOWN_OLD not in features:
                print(
                    "error: BernFeatures.kt anchor for the popover surface patch was not found (Bern template changed?)",
                    file=sys.stderr,
                )
                return 1
            features = features.replace(POPOVER_SURFACE_OLD, POPOVER_SURFACE_NEW, 1)
            features = features.replace(POPOVER_DROPDOWN_OLD, POPOVER_DROPDOWN_NEW, 1)
            features_changed = True
        if ALPHA_MARKER not in features:
            if POPOVER_COLOR_OLD not in features:
                print(
                    "error: BernFeatures.kt anchor for the translucent popover patch was not found (Bern template changed?)",
                    file=sys.stderr,
                )
                return 1
            features = features.replace(POPOVER_COLOR_OLD, POPOVER_COLOR_NEW, 1)
            features_changed = True
        if features_changed:
            features_path.write_text(features, encoding="utf-8", newline="\n")
            changed = True
    if not changed:
        return 0
    path.write_text(text, encoding="utf-8", newline="\n")
    print(f"patched {path} (reuse existing export folders, no duplicate top bar, rounded menus)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
