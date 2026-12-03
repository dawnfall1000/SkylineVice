"""Classify the "undetermined" structured/typed buffers of a memory-consumers.tsv.

GPU-free, read-only over the rendermap report. Usage:
  python -I tools/census/classify_unclassified_buffers.py --data D:/SkylineVice \
      [--run menu-x1] [--out target/census/unclassified-buffers-r22-p6.tsv]

Rule table (engine usage word of the producer, `usage_engine_hex`):
  014C9990 CreateRetailStructuredBufferWithView (owner p2: startup_prim_misc.rs
  view family, startup_crenderer_init KEY arm):
    bit 0x008 embedded auxiliary view (KEY_FLAGS & 8 in startup_crenderer_init.rs)
    bit 0x100 stock 0026A900 transfer destination (KEY_FLAGS 0x108 = the 0x2400 key
              buffer filled from CPU staging 0BF0FEF0)
    no write bit -> CPU-written, GPU-read (contents are the object's +0x18 CPU backing)
  025D58D0 CreateRetailTypedDisplayGridBuffer (owner p6: startup_prim_typedgrid.rs):
    admitted flag words 0x80|0x88|0x90|0x98 (+0x100 = indirect args); bit 0x80 is the
    writable grid lane -> GPU-written.
The write-bit meaning is an inference from the owners' admission tables, not an
ISA proof; `basis` records which rule fired.
"""
import argparse
import collections
import csv
import sys
from pathlib import Path

OWNER_P2 = "p2 startup_prim_misc.rs view family (014C9990)"
OWNER_P6 = "p6 startup_prim_typedgrid.rs (025D58D0)"
OWNER_KEY = "p2 startup_crenderer_init.rs KEY transfer arm (014C9990, flags 0x108)"


def classify(row):
    producer = row["producer_fn"].upper().replace("0X", "0x")
    usage = int(row["usage_engine_hex"], 16)
    size = int(row["bytes"])
    if producer == "0x025D58D0":
        if usage & 0x80:
            cls = "GPU-written GPU-read"
            native = "device-local storage buffer (STORAGE|TRANSFER_SRC|TRANSFER_DST), stays on GPU between GPU consumers"
            if usage & 0x100:
                native += "; INDIRECT_BUFFER for the ambient args admission"
            return cls, native, OWNER_P6, "usage bit 0x80 (typed grid writable lane)"
        return "CPU-written GPU-read", "device-local storage buffer + upload slice", OWNER_P6, "typed grid without write bit"
    if producer == "0x014C9990":
        if usage & 0x100:
            return ("CPU-written GPU-read (GPU copy destination)",
                    "device-local storage buffer filled by transfer from the CPU staging slice (vk_upload_ring)",
                    OWNER_KEY if (usage == 0x108 and size == 0x2400 and row["engine_format_hex"] == "0x2D") else OWNER_P2, "usage bit 0x100 = stock 0026A900 transfer destination")
        if usage & 0x80:
            return ("GPU-written GPU-read", "device-local storage buffer, GPU resident",
                    OWNER_P2, "usage bit 0x80")
        native = ("device-local storage buffer + upload slice from the object CPU backing"
                  if size > 0x10000 else
                  "device-local storage buffer; <=64 KiB: one upload-ring slice, never a host heap slab")
        return "CPU-written GPU-read", native, OWNER_P2, "no write/transfer bit (0x8 = embedded aux view only)"
    return "unclassified", "", "", "producer not in the rule table"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", default="D:/SkylineVice")
    ap.add_argument("--run", default="menu-x1")
    ap.add_argument("--out", default=None)
    a = ap.parse_args()
    data = Path(a.data)
    src = data / "target/rendermap" / a.run / "memory-consumers.tsv"
    out = Path(a.out) if a.out else data / "target/census/unclassified-buffers-r22-p6.tsv"
    rows = [r for r in csv.DictReader(src.open(newline=""), delimiter="\t")
            if r["kind"] == "buffer" and r["ownership_class"] == "undetermined"]
    fields = ["id", "producer_fn", "producer_name", "engine_format_hex", "usage_engine_hex", "bytes",
              "mapping_id", "class", "native_storage", "owner", "basis"]
    tally = collections.Counter()
    size = collections.Counter()
    with out.open("w", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(fields)
        for r in rows:
            cls, native, owner, basis = classify(r)
            w.writerow([r["id"], r["producer_fn"], r["producer_name"], r["engine_format_hex"],
                        r["usage_engine_hex"], r["bytes"], r["mapping_id"], cls, native, owner, basis])
            tally[(cls, owner)] += 1
            size[(cls, owner)] += int(r["bytes"])
    print(f"{len(rows)} undetermined buffers -> {out}")
    for k, n in tally.most_common():
        print(f"{n:6d} {size[k] / 1048576:8.2f} MiB  {k[0]} | {k[1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
