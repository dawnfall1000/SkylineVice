"""Generate title PLT breakpoints for the verified retail diagnostic image."""

import argparse
import csv
import hashlib
from pathlib import Path

from attach_ps5_arena import EXPECTED_PE


ROOT = Path(__file__).resolve().parents[2]
ELF_TO_PE_RVA = 0x10000
GRAPHICS_LIBRARIES = {"libSceAgc", "libSceAgcDriver", "libSceVideoOut"}
KERNEL_MEMORY_CALLS = {
    "sceKernelAllocateDirectMemory",
    "sceKernelAllocateMainDirectMemory",
    "sceKernelCheckedReleaseDirectMemory",
    "sceKernelMapDirectMemory",
    "sceKernelMapDirectMemory2",
    "sceKernelMapFlexibleMemory",
    "sceKernelMapNamedDirectMemory",
    "sceKernelMapNamedFlexibleMemory",
    "sceKernelMemoryPoolBatch",
    "sceKernelMemoryPoolCommit",
    "sceKernelMemoryPoolDecommit",
    "sceKernelMemoryPoolExpand",
    "sceKernelMemoryPoolReserve",
    "sceKernelMmap",
    "sceKernelMprotect",
    "sceKernelMunmap",
    "sceKernelReleaseDirectMemory",
    "sceKernelReserveVirtualRange",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original_pe", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.original_pe.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != EXPECTED_PE:
            parser.error("PE does not match the pinned retail conversion")

    commands = []
    with (ROOT / "evidence/ps5-library-sites.tsv").open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            library = row["library"]
            symbol = row["verified_name"] or row["nid"]
            if row["kind"] != "plt":
                continue
            if library not in GRAPHICS_LIBRARIES and (
                library != "libkernel" or symbol not in KERNEL_MEMORY_CALLS
            ):
                continue
            rva = int(row["elf_va"], 16) + ELF_TO_PE_RVA
            commands.append(
                f'bp retail+0x{rva:x} ".echo ENGINE_BOUNDARY {library} {symbol};r;dq @rsp L4;k;q"'
            )
    args.output.write_text(
        "\n".join([*commands, ".echo POST_ENTRY_TITLE_GUARDS_INSTALLED", "bl", "gc", ""]),
        encoding="ascii",
    )
    print(f"Wrote {len(commands)} title import breakpoints")


if __name__ == "__main__":
    main()
