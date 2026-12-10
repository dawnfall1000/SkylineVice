"""Install a decrypted PS5 save folder (save file + sce_sys/param.sfo) into the Kyty save tree.

Kyty keeps saves as plain folders: <run>/_SaveData/<TITLE>/<DIRNAME>/ with its own metadata
sce_sys/param.bin (SaveDataParam, 1328 bytes) and sce_sys/blocks.bin (u64). Both are derived
here from param.sfo.

A GarlicSaves decrypt returns the save file decoded (JSAV) next to chives.dat, which holds the
file as the game stores it: "SLAYER1\0", u32 version, u32 name length, name, u64 size, then the
ASAV container. The title reads the container, so that is what gets installed when chives.dat
is present. Memory saves (sce_sdmemory*) go to <TITLE>/<DIRNAME>/<user>/ with param.bin beside
the file. usage: install-decrypted-save.py <decrypted dir> <kyty run dir> <TITLE_ID> <DIRNAME>
"""
import os, shutil, struct, sys, time
from pathlib import Path

src, run, title, dirname = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4]
sfo = (src / "sce_sys" / "param.sfo").read_bytes()
assert sfo[:4] == b"\0PSF", "not a param.sfo"
key_off, data_off, count = struct.unpack_from("<III", sfo, 8)
fields = {}
for i in range(count):
    k, fmt, length, _max, d = struct.unpack_from("<HHIII", sfo, 0x14 + i * 16)
    name = sfo[key_off + k:sfo.index(b"\0", key_off + k)].decode()
    fields[name] = (fmt, sfo[data_off + d:data_off + d + length])
text = lambda n: fields.get(n, (0, b""))[1].split(b"\0")[0]
print({n: (v[1][:48] if v[0] != 0x404 else struct.unpack("<I", v[1][:4])[0]) for n, v in fields.items()})
blocks = struct.unpack("<Q", fields["SAVEDATA_BLOCKS"][1][:8])[0] if "SAVEDATA_BLOCKS" in fields else 96
memory = dirname.startswith("sce_sdmemory")
user = sys.argv[5] if len(sys.argv) > 5 else "1000"
dst = run / "_SaveData" / title / dirname / user if memory else run / "_SaveData" / title / dirname
if dst.exists():
    shutil.rmtree(dst)
shutil.copytree(src, dst, ignore=shutil.ignore_patterns("chives.*"))
chives = src / "chives.dat"
if chives.exists():
    c = chives.read_bytes()
    assert c[:8] == b"SLAYER1\0", "unknown chives.dat"
    n = struct.unpack_from("<I", c, 12)[0]
    name = c[16:16 + n].split(b"\0")[0].decode()
    size = struct.unpack_from("<Q", c, 16 + n)[0]
    body = c[24 + n:24 + n + size]
    assert len(body) == size and body[:4] == b"ASAV", (name, size, len(body), body[:4])
    (dst / name).write_bytes(body)
    print("container", name, size)
user_param = struct.unpack("<I", fields["SAVEDATA_LIST_PARAM"][1][:4])[0] if "SAVEDATA_LIST_PARAM" in fields else 0
param = struct.pack("<128s128s1024sIiq32s", text("MAINTITLE"), text("SUBTITLE"), text("DETAIL"), user_param, 0, int(time.time()), b"")
assert len(param) == 1328
if memory:
    (dst / "param.bin").write_bytes(param)
else:
    (dst / "sce_sys" / "param.bin").write_bytes(param)
    (dst / "sce_sys" / "blocks.bin").write_bytes(struct.pack("<Q", blocks))
# The title sorts its save list by the time Kyty reports, and Kyty reports the newest host file
# time of the directory (libSaveData newest_save_time). Give the files the save's own time
# (ASAV header +0x20), or every installed slot looks as new as the install.
container = dst / ("memory.dat" if memory else dirname.removeprefix("SAVEDATA"))
if container.is_file():
    with container.open("rb") as handle:
        head = handle.read(0x28)
    if len(head) == 0x28 and head[:4] == b"ASAV":
        stamp = struct.unpack_from("<Q", head, 0x20)[0]
        if 0 < stamp < 1 << 33:
            for p in dst.rglob("*"):
                if p.is_file():
                    os.utime(p, (stamp, stamp))
            print("file times set to", stamp)
print("installed", dst, "blocks", blocks, [p.name for p in dst.rglob("*") if p.is_file()])