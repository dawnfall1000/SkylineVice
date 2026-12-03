"""Generate title PLT breakpoints for the verified retail diagnostic image."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import csv
import hashlib
from pathlib import Path

from installers.abi.attach_ps5_arena import EXPECTED_PE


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
