"""Cut of the queued frame compute-copy loop of RunInitialFrameSetup (ELF 0318D693..0318D894).

Replaces the former UD2 stamp `ArenaAttachAnchor1353`. The loop copies the per-buffer CPU staging
array (`RetailFrameComputeCopyRecordTable`) into the destination root through `RendererCopyRegion
0026A900`. Reached only with a non-empty entry count (`je 0318D894` at 0318D68D is stock).

The 9 bytes at 0318D693 in the baseline PE are `jmp rel32; nop*4` (the converter's replacement for
`mov rcx, fs:[0]`); they are byte-checked and replaced by `jmp thunk; nop*4`. The thunk calls
`skylinevice_frame_compute_copies(image, r12 = record, rbx = buffer index)` and

  1 -> resumes at 0318D894 (stock continuation: clears [r12+4], then the frame tail; it reloads
       eax/ecx/r14/rbx itself and uses r12 as the record, which the thunk preserves);
  anything else -> focused UD2 (named refusal printed by the owner).

Registers r12 and rbx are callee-saved and are passed unchanged; the thunk's _SAVE/_RESTORE keeps
every other register and the flags. Run as a script for a byte-check preflight:
`attach_ps5_frame_compute_copies.py <retail.exe>`.
"""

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


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {"copies": b"skylinevice_frame_compute_copies"}
EXPORTS = tuple(_SYMBOLS.values())

# The converter already owns 0318D693 (its TLS thunk for `mov rcx, fs:[0]`); the stage audit requires
# every retarget to start on stock ELF bytes, so the cut sits on the next stock instruction
# `lea rax, [rax+rdx+0x2c]` at 0318D69C (the TLS load before it is harmless: r14 is reloaded at 0318D894).
SITE = sym("ArenaAttachAnchor1353") + 9  # 0318D69C
ORIGINAL = "488d44102c"
CONTINUE = 0x0318D894

# Check-only windows: the entry-count test that branches to the continuation, and the
# continuation's first instruction (`mov eax,[rip+..]`).
_ANCHORS = (
    (SITE - 15, "0f8401020000"),  # je 0318D894
    (SITE - 9, "e9b82c6a0c90909090"),  # converter TLS thunk jump at 0318D693
    (CONTINUE, "8b05f256d708"),
)


def install_frame_compute_copies(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append the byte-checked 0318D693 cut. Returns the number of patches."""
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected frame compute-copy bytes at ELF {site:#010x}")

    check(SITE, ORIGINAL)
    for site, original in _ANCHORS:
        check(site, original)

    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(SITE), ORIGINAL, iats)
    t.image()  # lea rdi, [image]
    t.emit("4c89e6")  # mov rsi, r12 (record)
    t.emit("4889da")  # mov rdx, rbx (buffer index)
    t.call("copies")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(CONTINUE)
    fragment = t.finish()

    app_retarget(_pe(SITE), ORIGINAL, base, b"\xe9")
    scene_code.extend(fragment)
    return 1


def _preflight():
    import struct

    pe_path = _SV_Path(_SV_sys.argv[1])
    data = bytearray(pe_path.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8) for i in range(count)]

    def read_bytes(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return bytes(data[raw + rva - va:raw + rva - va + size])
        raise ValueError(f"No file-backed section for {rva:#x}")

    patched = []
    scene = bytearray()
    install_frame_compute_copies(scene, 0x20000000, lambda name: 0x30000000,
                                 lambda site, original, target, opcode: patched.append(site), read_bytes)
    print(f"verified {len(_ANCHORS) + 1} windows, {len(patched)} detour, fragment {len(scene)} bytes")


if __name__ == "__main__":
    _preflight()
