"""Installer test of the 0318D693 frame compute-copy cut (no GPU, no title, no cargo).

Applies `install_frame_compute_copies` to an in-memory copy of the baseline retail PE and checks it
against independent ELF literals (disassembly 0318D661..0318D894 of RunInitialFrameSetup): the 9
baseline bytes at 0318D693 (`jmp rel32; nop*4`, the converter's `mov rcx, fs:[0]`), the `je 0318D894`
before it (0318D68D) and the continuation's first instruction. After attach: only the 9 bytes
changed, to `jmp thunk; nop*4`; the thunk passes r12/rbx, calls the export, tests for 1 and resumes
at 0318D894 (stock continuation) with the UD2 reject tail; the stamp ArenaAttachAnchor1353 is gone
from the arena installer; a corrupted window refuses the attach.

    py -3.12 tools/title-startup/tests/sched/test_ps5_frame_compute_copies.py --pe <retail.exe>
    (or SKYLINEVICE_BASELINE_PE=<retail.exe>)
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import os
import struct
import sys
from pathlib import Path

# Independent literals (ELF VAs).
SITE = 0x0318D69C  # lea rax, [rax+rdx+0x2c]: first stock instruction after the converter TLS thunk
TLS_JUMP = (0x0318D693, "e9b82c6a0c90909090")  # converter TLS thunk jmp + 4 nops (left in place)
CONTINUE = 0x0318D894
BASELINE = "488d44102c"
JE_CONTINUE = (0x0318D68D, "0f8401020000")  # je 0318D894 (0318D68D + 6 + 0x201)
CONTINUE_HEAD = (CONTINUE, "8b05f256d708")  # mov eax, [rip+0x8d756f2]
PE_SHIFT = 0x10000
SCENE_RVA = 0x20000000
IAT_RVA = 0x30000000


def load_pe(path):
    data = bytearray(path.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8) for i in range(count)]
    return data, sections


def file_offset(sections, rva, size):
    for _, va, raw_size, raw in sections:
        if va <= rva and rva + size <= va + raw_size:
            return raw + rva - va
    raise ValueError(f"no file-backed section for {rva:#x}")


def attach(module, data, sections):
    patches, scene = [], bytearray()

    def read_bytes(rva, size):
        at = file_offset(sections, rva, size)
        return bytes(data[at:at + size])

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(sections, site, len(expected))
        assert data[at:at + len(expected)] == expected, f"unexpected bytes at {site:#x}"
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(len(expected), b"\x90")
        patches.append((site, len(expected), target))

    count = module.install_frame_compute_copies(scene, SCENE_RVA, lambda name: IAT_RVA, app_retarget, read_bytes)
    return count, patches, scene


def run(pe_paths):
    import installers.sched.attach_ps5_frame_compute_copies as module

    assert module.EXPORTS == (b"skylinevice_frame_compute_copies",)
    assert module.SITE == SITE and module.CONTINUE == CONTINUE, f"{module.SITE:#x}"
    assert module.ORIGINAL == BASELINE
    # The je in the title really lands on the continuation.
    assert JE_CONTINUE[0] + 6 + struct.unpack("<i", bytes.fromhex(JE_CONTINUE[1])[2:])[0] == CONTINUE

    arena = (Path(module.__file__).resolve().parents[1] / "abi" / "attach_ps5_arena.py").read_text(encoding="utf8")
    assert 'pe_sym("ArenaAttachAnchor1353")' not in arena, "the UD2 stamp is still in the stamp list"
    assert "install_frame_compute_copies(" in arena and "FRAME_COMPUTE_COPIES" in arena

    for pe_path in pe_paths:
        data, sections = load_pe(pe_path)
        baseline = bytes(data)
        at = file_offset(sections, SITE + PE_SHIFT, 5)
        assert baseline[at:at + 5] == bytes.fromhex(BASELINE), "baseline bytes differ"
        for site, word in (JE_CONTINUE, CONTINUE_HEAD, TLS_JUMP):
            o = file_offset(sections, site + PE_SHIFT, len(word) // 2)
            assert baseline[o:o + len(word) // 2] == bytes.fromhex(word), f"baseline window {site:#x}"

        count, patches, scene = attach(module, data, sections)
        assert count == 1 and patches == [(SITE + PE_SHIFT, 5, SCENE_RVA)], patches
        rel = struct.unpack_from("<i", data, at + 1)[0]
        assert data[at] == 0xE9 and SITE + PE_SHIFT + 5 + rel == SCENE_RVA
        assert bytes(data[:at]) == baseline[:at] and bytes(data[at + 5:]) == baseline[at + 5:], \
            "bytes outside the 5-byte cut changed"

        # Thunk: image -> rdi, r12 -> rsi, rbx -> rdx, call [IAT], `cmp eax,1; jne reject`, restore,
        # `jmp 0318D894`, reject: restore, UD2.
        lea = scene.find(b"\x48\x8d\x3d")
        assert lea > 0
        assert scene[lea + 7:lea + 13] == bytes.fromhex("4c89e64889da"), "r12/rbx are not passed as rsi/rdx"
        call = scene.find(b"\xff\x15", lea)
        assert call > lea and SCENE_RVA + call + 6 + struct.unpack_from("<i", scene, call + 2)[0] == IAT_RVA
        assert scene[call + 6:call + 11] == bytes.fromhex("83f8010f85")
        assert scene.endswith(b"\x0f\x0b")
        jumps = [i for i in range(call, len(scene) - 4)
                 if scene[i] == 0xE9 and SCENE_RVA + i + 5 + struct.unpack_from("<i", scene, i + 1)[0] == CONTINUE + PE_SHIFT]
        assert len(jumps) == 1, "exactly one resume at 0318D894"
        reject = SCENE_RVA + struct.unpack_from("<i", scene, call + 11)[0] + call + 11 + 4
        assert reject - SCENE_RVA == jumps[0] + 5, "the reject tail directly follows the resume"

        # A corrupted baseline window refuses the attach.
        for site, size in ((SITE, 5), (TLS_JUMP[0], 9), (JE_CONTINUE[0], 6), (CONTINUE, 6)):
            for k in (0, size - 1):
                corrupt = bytearray(baseline)
                corrupt[file_offset(sections, site + PE_SHIFT + k, 1)] ^= 0xFF
                try:
                    attach(module, corrupt, sections)
                except ValueError:
                    continue
                raise AssertionError(f"corrupted ELF {site + k:#x} was accepted")
        print(f"{pe_path}: 0318D693 frame compute copies cut, fragment {len(scene)} bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pe", type=Path, action="append", default=[])
    args = parser.parse_args()
    pes = args.pe or ([Path(os.environ["SKYLINEVICE_BASELINE_PE"])]
                      if os.environ.get("SKYLINEVICE_BASELINE_PE") else [])
    if not pes:
        sys.exit("pass --pe or set SKYLINEVICE_BASELINE_PE")
    run(pes)
    print("ok")


if __name__ == "__main__":
    main()
