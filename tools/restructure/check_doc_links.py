#!/usr/bin/env python3
"""Assert that every `docs/...` path and every relative markdown link in the
tracked tree points at something that exists.

  py -3 tools/restructure/check_doc_links.py [--root <repo>] [-v]

Checked in every tracked text file outside third_party/:
  * root-relative tokens `docs/<path>` (not preceded by a path/URL character;
    anchors, `:line` suffixes and trailing punctuation are stripped; tokens with
    placeholders `<`, `*`, `...`, `{` are skipped),
  * relative links `](target)` in *.md files (http(s)/mailto/#anchor skipped; links into git-ignored local trees
    such as target/ or _decomp/ are skipped).
Exit code 0 when nothing is broken, 1 otherwise.
"""
import argparse
import os
import re
import subprocess
import sys

TOKEN = re.compile(r"(?<![A-Za-z0-9_.\-/\\:])docs/[A-Za-z0-9_.\-/]+")
MDLINK = re.compile(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
SKIP_PREFIX = ("third_party/", ".Vulkan-Encyclopedia/", "tools/kyty/patches/", "target/")  # patches mirror third_party byte for byte
# Git-ignored local trees: links into them are evidence pointers, not repo docs.
LOCAL_ONLY = ("target/", "_decomp/", "evidence/", "external/", "_ref/", "scratch/", "_SDK/", "build/", ".hermes/")


# docs/ paths that name files inside OTHER repositories (AnyPS5, ReScaleFrame).
EXTERNAL = {"docs/dev/debt/shader.md", "docs/research/rule5-audit.md"}


def tracked(root):
    out = subprocess.run(["git", "-C", root, "ls-files", "-z"], capture_output=True, check=True).stdout
    return [p for p in out.decode("utf-8", "replace").split("\0") if p]


def read_text(path):
    try:
        with open(path, "rb") as fh:
            data = fh.read()
    except OSError:
        return None
    if b"\0" in data[:8192] or len(data) > 8_000_000:
        return None
    return data.decode("utf-8", "replace")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..")))
    ap.add_argument("-v", action="store_true")
    a = ap.parse_args()
    root = a.root
    broken = []
    checked = 0
    for rel in tracked(root):
        if rel.startswith(SKIP_PREFIX):
            continue
        full = os.path.join(root, rel)
        if not os.path.isfile(full):
            continue
        text = read_text(full)
        if text is None:
            continue
        for n, line in enumerate(text.splitlines(), 1):
            for m in TOKEN.finditer(line):
                tok = m.group(0).rstrip(".-_/") if not m.group(0).endswith("/") else m.group(0)
                if line[m.end():m.end() + 1] in ("<", "*", "{") or tok.endswith("..."):
                    continue
                if "..." in tok:
                    continue
                if tok in EXTERNAL:
                    continue
                checked += 1
                if not os.path.exists(os.path.join(root, tok)):
                    broken.append((rel, n, tok))
            if rel.endswith(".md"):
                for m in MDLINK.finditer(line):
                    tgt = m.group(1).split("#")[0]
                    if not tgt or re.match(r"^[a-z][a-z0-9+.-]*:", tgt, re.I) or tgt.startswith("/"):
                        continue
                    norm = os.path.normpath(os.path.join(root, os.path.dirname(rel), tgt))
                    relnorm = os.path.relpath(norm, root).replace(os.sep, "/") + "/"
                    # Only links into docs/ or to root-level files are doc links;
                    # source-file links are not this checker's business.
                    if relnorm.startswith(LOCAL_ONLY) or relnorm.startswith("../"):
                        continue
                    if not (relnorm.startswith("docs/") or "/" not in relnorm.rstrip("/")):
                        continue
                    checked += 1
                    if not os.path.exists(norm):
                        broken.append((rel, n, "](" + m.group(1) + ")"))
    for rel, n, tok in broken:
        print(f"{rel}:{n}: missing {tok}")
    print(f"checked {checked} references, {len(broken)} broken")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
