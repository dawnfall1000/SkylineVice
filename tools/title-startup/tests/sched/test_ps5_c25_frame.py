"""Installer test of the 000B55E0 entry cut (no GPU, no title, no cargo).

Applies `install_c25_frame` to an in-memory copy of the baseline retail PE and checks it against
independent ELF literals (pseudo-C 000B55E0.c, `ps5-vehicle-2lyr-compute-c25-sites.tsv`, S5 spec
3.7): the function start and its prologue bytes, and the three callers' `call rel32` words whose
decoded target is 000B55E0. After attach: the prologue is `jmp thunk; nop`, every caller is
unpatched, the thunk returns with `ret` on 1 and ends in UD2, the old 000B561C cut and its
module are gone, and a corrupted prologue or caller window refuses the attach.

    py -3.12 tools/title-startup/tests/sched/test_ps5_c25_frame.py --pe <retail.exe>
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
import importlib.util
import os
import struct
import sys
from pathlib import Path

# Independent literals (ELF VAs).
ENTRY = 0x000B55E0
PROLOGUE = "554889e54157415641554154534881ec88150000"  # push rbp .. sub rsp,1588h
CALLERS = (
    (0x0113C930, "e8ab8cf7fe"),  # RenderRetailRegularCallback
    (0x03185218, "e8c303f3fc"),  # ProcessDecalHitDetectionPass_Candidate (type-36 job)
    (0x05308C71, "e86ac9dafa"),  # FinishRetailAlternateOutputRenderCallback
)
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

    count = module.install_c25_frame(scene, SCENE_RVA, lambda name: IAT_RVA, app_retarget, read_bytes)
    return count, patches, scene


def run(pe_paths):
    import installers.sched.attach_ps5_c25_frame as module

    assert importlib.util.find_spec("installers.sched.attach_ps5_c25_post_admission") is None, \
        "the 000B561C post-admission installer still exists"
    assert module.EXPORTS == (b"skylinevice_c25_frame",)
    assert module.SITE == ENTRY, f"{module.SITE:#x}"
    for pe_path in pe_paths:
        data, sections = load_pe(pe_path)
        baseline = bytes(data)
        at = file_offset(sections, ENTRY + PE_SHIFT, len(PROLOGUE) // 2)
        assert baseline[at:at + len(PROLOGUE) // 2] == bytes.fromhex(PROLOGUE), "baseline prologue differs"
        for site, word in CALLERS:
            o = file_offset(sections, site + PE_SHIFT, 5)
            assert baseline[o:o + 5] == bytes.fromhex(word), f"baseline caller {site:#x}"
            target = (site + 5 + struct.unpack("<i", bytes.fromhex(word)[1:])[0]) & 0xFFFFFFFF
            assert target == ENTRY, f"{site:#x} calls {target:#x}"

        count, patches, scene = attach(module, data, sections)
        assert count == 1 and patches == [(ENTRY + PE_SHIFT, 6, SCENE_RVA)], patches
        at = file_offset(sections, ENTRY + PE_SHIFT, 6)
        rel = struct.unpack_from("<i", data, at + 1)[0]
        assert data[at] == 0xE9 and ENTRY + PE_SHIFT + 5 + rel == SCENE_RVA and data[at + 5] == 0x90
        # Only the first six bytes changed; the rest of the prologue and the callers are stock.
        rest = len(PROLOGUE) // 2 - 6
        assert bytes(data[at + 6:at + 6 + rest]) == bytes.fromhex(PROLOGUE)[6:]
        for site, word in CALLERS:
            o = file_offset(sections, site + PE_SHIFT, 5)
            assert bytes(data[o:o + 5]) == bytes.fromhex(word), f"caller {site:#x} was patched"
        assert bytes(data[:at]) == baseline[:at] and bytes(data[at + 6:]) == baseline[at + 6:], \
            "bytes outside the cut changed"
        # Thunk: return word -> rsi, image -> rdi, call [IAT], `cmp eax,1; jne reject`, ret, UD2.
        assert bytes.fromhex("4c8b9c2400020000498bb3d0000000") in scene
        assert bytes.fromhex("83f8010f85") in scene
        assert scene.endswith(b"\x0f\x0b")
        call = scene.find(b"\xff\x15")
        assert call > 0 and SCENE_RVA + call + 6 + struct.unpack_from("<i", scene, call + 2)[0] == IAT_RVA
        assert b"\xc3" in scene[call:], "no return after the native owner"
        body = range(ENTRY + PE_SHIFT, 0x000B8A86 + PE_SHIFT)
        assert not any(scene[i] == 0xE9 and SCENE_RVA + i + 5 + struct.unpack_from("<i", scene, i + 1)[0] in body
                       for i in range(call, len(scene) - 4)), "thunk resumes into the title body"

        # A corrupted prologue or caller refuses the attach.
        for site in (ENTRY, ENTRY + 8) + tuple(s for s, _ in CALLERS):
            corrupt = bytearray(baseline)
            corrupt[file_offset(sections, site + PE_SHIFT, 1)] ^= 0xFF
            try:
                attach(module, corrupt, sections)
            except ValueError:
                continue
            raise AssertionError(f"corrupted ELF {site:#x} was accepted")
        print(f"{pe_path}: 000B55E0 entry cut, 3 stock callers, fragment {len(scene)} bytes")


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
