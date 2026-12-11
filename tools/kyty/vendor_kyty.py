"""Maintain the vendored KytyPS5 tree (third_party/KytyPS5) as pristine upstream + a patch series.

third_party/KytyPS5 = `git archive <PINNED commit>` of upstream KytyPS5, with the
patches in tools/kyty/patches/ applied in name order. Every SkylineVice change
to Kyty is one of those patches, relative to the Kyty root.

    py -3 tools/kyty/vendor_kyty.py check  [--upstream <KytyPS5 git checkout or URL>]
        Rebuild pristine + series in a scratch directory and compare it with the
        vendored tree. Exit 1 on any difference (an edit that is not in a patch).
    py -3 tools/kyty/vendor_kyty.py export NAME FILE... [--upstream ...]
        Write tools/kyty/patches/NAME.patch: the vendored FILEs (Kyty-root
        relative) against pristine + all patches sorting before NAME.
    py -3 tools/kyty/vendor_kyty.py apply PATCH [--name NNNN-topic]
        Apply an external Kyty-root-relative patch (e.g. an HLE gap patch) to the
        vendored tree and record it in the series.

Equivalent manual apply from the repository root:
    git apply --directory=third_party/KytyPS5 path/to/kyty-root-relative.patch
"""

import argparse
import filecmp
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
VENDOR = REPO / "third_party" / "KytyPS5"
PATCHES = Path(__file__).resolve().parent / "patches"
DEFAULT_UPSTREAM = [REPO / "_ref" / "KytyPS5", Path("D:/SkylineVice/_ref/KytyPS5"),
                    "https://github.com/KytyPS5/KytyPS5.git"]


def pinned():
    info = {"submodules": []}
    for line in (VENDOR / "PINNED").read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        key, _, value = line.partition(" ")
        if key == "submodule":
            info["submodules"].append(value.split()[0])
        else:
            info[key] = value.strip()
    return info


def git(*args, cwd=None, check=True, capture=False):
    result = subprocess.run(["git", *args], cwd=cwd, check=check,
                            stdout=subprocess.PIPE if capture else None)
    return result.stdout if capture else result


def pristine(upstream, commit, dest):
    """Extract `git archive commit` from upstream into dest."""
    sources = [upstream] if upstream else DEFAULT_UPSTREAM
    for source in sources:
        source = str(source)
        if not source.startswith("http") and not (Path(source) / ".git").exists():
            continue
        repo = source
        if source.startswith("http"):
            repo = str(Path(dest).parent / "upstream.git")
            git("init", "--quiet", "--bare", repo)
            git("--git-dir", repo, "fetch", "--quiet", "--depth", "1", source, commit)
        archive = Path(dest).parent / "pristine.tar"
        with open(archive, "wb") as out:
            subprocess.run(["git", "--git-dir", str(Path(repo) / ".git") if Path(repo, ".git").exists() else repo,
                            "archive", "--format=tar", commit], check=True, stdout=out)
        with tarfile.open(archive) as tar:
            tar.extractall(dest, filter="data")
        return
    raise SystemExit("no KytyPS5 upstream found (pass --upstream)")


def series(before=None):
    patches = sorted(p for p in PATCHES.glob("*.patch"))
    return [p for p in patches if before is None or p.stem < before]


def build_base(upstream, scratch, before=None):
    base = Path(scratch) / "kyty"
    base.mkdir()
    pristine(upstream, pinned()["commit"], base)
    # Line endings follow the vendored checkout; apply with --ignore-whitespace like the series was made.
    for patch in series(before):
        result = subprocess.run(["git", "apply", "--whitespace=nowarn", str(patch)], cwd=base)
        if result.returncode:
            raise SystemExit(f"{patch.name} does not apply to pristine + earlier patches")
    return base


def walk(root, skip):
    for dirpath, dirnames, filenames in os.walk(root):
        rel = Path(dirpath).relative_to(root)
        # Dependency checkouts can survive removal from PINNED. They are not
        # vendored files; do not compare or delete a user's ignored clones.
        dirnames[:] = [d for d in dirnames if (rel / d).as_posix() not in skip
                      and d != ".git" and not (Path(dirpath) / d / ".git").exists()]
        for f in filenames:
            yield (rel / f).as_posix()


def same(a, b):
    if filecmp.cmp(a, b, shallow=False):
        return True
    # git checkouts may differ only in CRLF/LF (core.autocrlf).
    return Path(a).read_bytes().replace(b"\r\n", b"\n") == Path(b).read_bytes().replace(b"\r\n", b"\n")


def check(args):
    info = pinned()
    skip = set(info["submodules"])
    with tempfile.TemporaryDirectory() as scratch:
        base = build_base(args.upstream, scratch)
        ours = set(walk(VENDOR, skip)) - {"PINNED"}
        theirs = set(walk(base, skip))
        bad = sorted(ours ^ theirs) + sorted(f for f in ours & theirs if not same(VENDOR / f, base / f))
    for f in bad:
        print("differs from pristine + series:", f)
    print(f"vendored KytyPS5 {info['commit'][:7]} + {len(series())} patches: "
          + ("OK" if not bad else f"{len(bad)} file(s) differ"))
    return 1 if bad else 0


def export(args):
    with tempfile.TemporaryDirectory() as scratch:
        base = build_base(args.upstream, scratch, before=args.name)
        work = Path(scratch) / "diff"
        for side, root in (("a", base), ("b", VENDOR)):
            for f in args.files:
                src = root / f
                if src.exists():
                    (work / side / f).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(src, work / side / f)
        (work / "a").mkdir(parents=True, exist_ok=True)
        (work / "b").mkdir(parents=True, exist_ok=True)
        diff = subprocess.run(["git", "-c", "core.autocrlf=false", "diff", "--no-index", "--binary",
                               "--src-prefix=", "--dst-prefix=", "a", "b"],
                              cwd=work, stdout=subprocess.PIPE).stdout
    # git prints a/<f> and b/<f> because the directories are named a and b.
    out = PATCHES / f"{args.name}.patch"
    out.write_bytes(diff)
    print(f"wrote {out} ({len(diff)} bytes, {len(args.files)} files)")


def apply(args):
    patch = Path(args.patch).resolve()
    subprocess.run(["git", "apply", "--directory=third_party/KytyPS5", str(patch)], cwd=REPO, check=True)
    name = args.name or f"{len(series()) + 1:04d}-{patch.stem}"
    shutil.copyfile(patch, PATCHES / f"{name}.patch")
    print(f"applied {patch} and recorded tools/kyty/patches/{name}.patch")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--upstream", help="KytyPS5 git checkout or URL holding the PINNED commit")
    sub = parser.add_subparsers(dest="mode", required=True)
    sub.add_parser("check")
    e = sub.add_parser("export")
    e.add_argument("name")
    e.add_argument("files", nargs="+")
    a = sub.add_parser("apply")
    a.add_argument("patch")
    a.add_argument("--name")
    args = parser.parse_args()
    sys.exit({"check": check, "export": export, "apply": apply}[args.mode](args) or 0)


if __name__ == "__main__":
    main()
