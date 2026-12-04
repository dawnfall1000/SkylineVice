"""Offline byte check of the 000B561C regular post-admission cut (no GPU, no title).

    py -3.12 -I tools/title-startup/tests/sched/test_ps5_c25_post_admission.py --pe <retail.exe>
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next(p / "tools/title-startup" for p in _SV_Path(__file__).resolve().parents
                 if (p / "tools/title-startup/installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import struct

from installers.sched import attach_ps5_c25_post_admission as cut


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--pe", type=_SV_Path, required=True)
    args = parser.parse_args()
    data = bytearray(args.pe.read_bytes())
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    optional = struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + optional + 40 * i + 8) for i in range(count)]

    def file_offset(rva, size):
        for _, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(f"no file-backed section for {rva:#x}")

    def read_bytes(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    patches = []

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        assert data[at:at + len(expected)] == expected
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(len(expected), b"\x90")
        patches.append((site, target))

    scene_rva, iat = 0x20000000, 0x30000000
    scene = bytearray()
    assert cut.install_c25_post_admission(scene, scene_rva, lambda name: iat, app_retarget, read_bytes) == 1
    assert patches == [(cut.SITE + 0x10000, scene_rva)]
    # The native arm ends in `jmp 000B83A8` (PE 000C83A8) and the reject arm in UD2.
    epilogue = cut.EPILOGUE + 0x10000
    jumps = [scene_rva + i + 5 + struct.unpack_from("<i", scene, i + 1)[0]
             for i in range(len(scene) - 5) if scene[i] == 0xE9]
    assert epilogue in jumps, "native arm does not resume at the cookie epilogue"
    assert scene.endswith(b"\x0f\x0b")
    # Corrupt an anchor: the installer must refuse.
    at = file_offset(0x000B560F + 0x10000, 1)
    data[at] ^= 0xFF
    try:
        cut.install_c25_post_admission(bytearray(), scene_rva, lambda name: iat, app_retarget, read_bytes)
    except ValueError:
        pass
    else:
        raise AssertionError("corrupted anchor accepted")
    print(f"ok: 000B561C cut, fragment {len(scene)} bytes, resumes at {epilogue:#x}")


if __name__ == "__main__":
    main()
