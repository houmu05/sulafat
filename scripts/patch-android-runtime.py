#!/usr/bin/env python3
"""Patch Bern's generated Android exportPath to reuse existing folders.

Bern 0.7.1 always creates a brand-new document for the exported root, so
exporting a `Sulafat Downloads` folder on every download would produce
`Sulafat Downloads (2)`, `(3)`, ... instead of adding files to the same
folder. This patch is applied after Bern generates the Android project and
before Gradle compiles it (see scripts/linux-cargo-wrapper.sh).
"""

import sys
from pathlib import Path

MARKER = "// lilt: reuse existing export folder"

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
    text = path.read_text(encoding="utf-8")
    if MARKER in text and NEW in text.replace("\r\n", "\n"):
        return 0
    normalized = text.replace("\r\n", "\n")
    if MARKER in normalized and "childTarget(parentUri" in normalized:
        return 0
    if OLD not in normalized:
        print(
            "error: BernRuntime.kt anchor for exportPath patch was not found "
            "(Bern template changed?)",
            file=sys.stderr,
        )
        return 1
    patched = normalized.replace(OLD, NEW, 1)
    if MARKER not in patched:
        print("error: exportPath patch did not apply", file=sys.stderr)
        return 1
    path.write_text(patched, encoding="utf-8", newline="\n")
    print(f"patched {path} (reuse existing export folders)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
