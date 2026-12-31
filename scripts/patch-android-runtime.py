#!/usr/bin/env python3
"""Patch Bern's generated Android runtime for Sulafat.

Bern 0.7.1 always creates a brand-new document for the exported root, so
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
"""

import sys
from pathlib import Path

MARKER = "// lilt: reuse existing export folder"

TOP_BAR_MARKER = "// lilt: phone pages carry their own title on the canvas"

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
    if not changed:
        return 0
    path.write_text(text, encoding="utf-8", newline="\n")
    print(f"patched {path} (reuse existing export folders, no duplicate top bar)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
