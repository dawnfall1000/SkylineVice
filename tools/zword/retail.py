"""PS5 retail only. Project reviewed names into Zword and page named pseudo-C."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
TEXT = ROOT / "_decomp-text/ps5-retail"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
ID = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
AUTHOR = "SkylineVice-IDA"
STORE = Path(os.environ.get("ZWORD_STORE", Path.home() / "zword/store"))
INSTALL = Path(os.environ.get("LOCALAPPDATA", ".")) / "zword/zword-v0.2.1-x86_64-pc-windows-msvc"
CLI = os.environ.get("ZWORD_EXE") or shutil.which("zword") or str(INSTALL / "zword.exe")
OUT = ROOT / "target/zword/ps5-retail"
KINDS = {"function": "function_name", "data": "global_name"}


def call(command, *args):
    p = subprocess.run([CLI, command, "--store", STORE, *args], capture_output=True,
                       encoding="utf-8", timeout=180, check=False)
    if p.returncode:
        raise ValueError((p.stderr + p.stdout)[-1800:])
    result = json.loads(p.stdout)
    if result.get("status") in ("error", "conflict", "preparing"):
        raise ValueError(str(result)[:600])
    if result.get("binary_id", ID) != ID:
        raise ValueError("unexpected binary ID")
    return result


def rows(filename):
    with (TEXT / filename).open(encoding="utf-8") as f:
        next(f)
        for line in f:
            va, field, value = line.rstrip("\r\n").split("\t", 2)
            yield int(va, 16), field, value


def desired():
    # A code label is not a function boundary. Keep long names verbatim in
    # the TSV rather than truncating to Zword's 128-byte limit.
    return {(KINDS[k], va): name for va, name, k in rows("names.tsv")
            if k in KINDS and len(name.encode()) <= 128}


def edits(want, snapshot):
    if snapshot["binary_id"] != ID:
        raise ValueError("wrong annotation set")
    left = want.copy()
    for entry in snapshot["entries"]:
        if entry["kind"] not in KINDS.values():
            continue
        key = entry["kind"], int(entry["key"], 16)
        if key not in left:
            if entry.get("author") == AUTHOR:
                raise ValueError(f"obsolete managed annotation {key}, review before removing")
            continue
        if entry["value"] == left[key]:
            del left[key]
        elif entry.get("author") != AUTHOR or entry.get("by") != "agent":
            raise ValueError(f"independent annotation at {key}, reconcile in IDA first")
    return [dict(kind=k, address=hex(a), value=v) for (k, a), v in left.items()]


def code_bytes(va, length):
    """Read the exact ELF backing for a code VA, including execute-only PT_LOAD."""
    if va < 0 or not 1 <= length <= 256:
        raise ValueError("expected a code VA and 1 to 256 bytes")
    with ELF.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != ID:
            raise ValueError("retail ELF hash mismatch")
        f.seek(0)
        header = f.read(64)
        phoff = struct.unpack_from("<Q", header, 32)[0]
        stride, count = struct.unpack_from("<HH", header, 54)
        matches = []
        for i in range(count):
            f.seek(phoff + i * stride)
            kind, flags, offset, base, _, size, _, _ = struct.unpack("<II6Q", f.read(56))
            if kind == 1 and flags & 1 and base <= va and va + length <= base + size:
                matches.append(offset + va - base)
        if len(matches) != 1:
            raise ValueError("expected one executable file-backed ELF range")
        f.seek(matches[0])
        data = f.read(length)
        if len(data) != length:
            raise ValueError("short ELF read")
        return matches[0], data


def sync():
    with ELF.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != ID:
            raise ValueError("retail ELF hash mismatch")
    if call("import", ELF)["binary_id"] != ID:
        raise ValueError("import identity mismatch")
    want = desired()
    before = call("annotations-export", ID)
    changes = edits(want, before)
    revision = before["revision"]
    for start in range(0, len(changes), 4096):
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "edits.json"
            path.write_text(json.dumps(changes[start:start+4096]), encoding="utf-8")
            call("annotate", ID, "--by", "agent", "--author", AUTHOR,
                 "--expected-revision", str(revision), "--edits", "@" + str(path))
            revision += 1
    after = call("annotations-export", ID)
    if edits(want, after):
        raise ValueError("Zword annotation readback mismatch")
    print(f"{ID} revision {after['revision']}  verified {len(want)} names  edits {len(changes)}")


def lookup(query):
    try:
        va = int(query, 16)
    except ValueError:
        va = None
    for address, name, kind in rows("names.tsv"):
        if (va is not None and address == va) or name == query:
            return address, name, kind
    funcs = ROOT / "target/rmap/modules/dump/funcs.tsv"
    if va is not None and funcs.is_file():
        with funcs.open(encoding="utf-8", errors="replace") as f:
            for line in f:
                start = line.split("\t", 1)[0]
                if start and int(start, 16) == va:
                    return va, f"sub_{va:X}", "function"
    raise ValueError("unknown PS5 name or VA, use an exact entry from names.tsv")


def decompile(va, name, kind):
    if kind != "function":
        raise ValueError(f"{name} is {kind}, use the containing function")
    # Use IDA's entry VA. A partial graph can have a complete text export.
    offset, pages, pin = 0, [], None
    for _ in range(64):
        page = call("decompile", ID, hex(va), "--assume-entry", "--detail", "full",
                    "--max-bytes", "1048576", "--offset", str(offset))
        if page["binary_id"] != ID or int(page["address"], 16) != va or page["offset"] != offset:
            raise ValueError("unexpected function or page")
        meta = page["decompilation"]
        current = (meta["artifact_id"], meta["graph_artifact_id"],
                   page.get("annotations", {}).get("revision"))
        if pin is not None and current != pin:
            raise ValueError("analysis or annotation revision changed, retry")
        pin = current
        if (len(name.encode()) <= 128 and not name.startswith("sub_")
                and page.get("annotations", {}).get("function", {}).get("name") != name):
            raise ValueError("canonical name missing or stale, run sync")
        pages.append(page["pseudocode"].rstrip("\r\n"))
        if page.get("next_offset") is None:
            if not page["complete_text"] or meta["coverage"]["output_limited"]:
                raise ValueError("text truncated, inspect the pinned graph")
            break
        if page["next_offset"] <= offset:
            raise ValueError("page cursor did not advance")
        offset = page["next_offset"]
    else:
        raise ValueError("too many pseudo-C pages")
    body = "\n".join(pages) + "\n"
    if not body.strip():
        raise ValueError("empty pseudo-C")
    header = (f"// PS5 retail {ID}  {va:08X} {name}\n"
              f"// Zword {page['analysis_status']}  graph {pin[1]}  artifact {pin[0]}\n"
              f"// Annotation revision {pin[2]}  entry supplied by IDA  inferred pseudo-C\n")
    dest = OUT / f"{va:08X}.c"
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=OUT, delete=False, mode="w", encoding="utf-8", newline="\n") as f:
        f.write(header + body)
    os.replace(f.name, dest)
    return dest, page["analysis_status"], body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("sync", help="verify the ELF, import and reconcile names")
    info = sub.add_parser("lookup", help="show the canonical name and local comments")
    info.add_argument("query")
    info.add_argument("--chars", type=int, default=600)
    site = sub.add_parser("site", help="check original instruction bytes at a hex ELF VA")
    site.add_argument("va", type=lambda s: int(s, 16))
    site.add_argument("--length", type=int, default=16)
    dec = sub.add_parser("decompile", help="export local pseudo-C and print a short window")
    dec.add_argument("query")
    dec.add_argument("--start", type=int, default=1, help="first body line, starting at one")
    dec.add_argument("--lines", type=int, default=16)
    dec.add_argument("--find", help="case-insensitive substring, show matching lines only")
    args = parser.parse_args()
    if args.command == "sync":
        return sync()
    if args.command == "site":
        offset, data = code_bytes(args.va, args.length)
        print(f"{args.va:08X} file={offset:#x} bytes={data.hex()}")
        return
    va, name, kind = lookup(args.query)
    if args.command == "lookup":
        print(f"{va:08X} {kind} {name}")
        for address, field, comment in rows("comments.tsv"):
            if address == va:
                print(field, comment[:args.chars], "..." if len(comment) > args.chars else "")
        return
    path, status, body = decompile(va, name, kind)
    lines = body.splitlines()
    print(f"{va:08X} {name}  analysis={status}  {len(lines)} lines  {path.relative_to(ROOT)}")
    remaining = args.lines
    for i, line in enumerate(lines, 1):
        if remaining <= 0:
            break
        if i >= args.start and (not args.find or args.find.casefold() in line.casefold()):
            print(f"{i:5} {line[:320]}")
            remaining -= 1


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as exc:
        sys.exit(f"zword: {exc}")
