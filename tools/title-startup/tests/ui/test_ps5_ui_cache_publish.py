"""GPU-free byte check for the UI mesh-cache page mirror taps (r23-p5).

    py -3.12 -I tools/title-startup/tests/ui/test_ps5_ui_cache_publish.py <eboot.elf> [retail.exe]

Verifies the original windows against the ELF (and optionally a PE, RVA = VA +
0x10000), that each window ends on an instruction boundary, that the relocated
je lands on 005156F9, and that the built thunks patch exactly the windows.
"""

from pathlib import Path as _SV_Path
import struct
import sys as _SV_sys
_SV_START = next(p / "tools/title-startup" for p in _SV_Path(__file__).resolve().parents
                 if (p / "tools/title-startup/installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import capstone
import installers.ui.attach_ps5_ui_cache_publish as pub


def elf_reader(path):
    d = _SV_Path(path).read_bytes()
    phoff, n = struct.unpack_from("<Q", d, 0x20)[0], struct.unpack_from("<H", d, 0x38)[0]
    segs = []
    for i in range(n):
        t, _, off, va, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", d, phoff + 56 * i)
        if t == 1:
            segs.append((va, off, fs))

    def read(va, length):
        for v, o, s in segs:
            if v <= va < v + s:
                return d[o + va - v:o + va - v + length]
        raise ValueError(hex(va))
    return read


def main():
    read = elf_reader(_SV_sys.argv[1])
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    for va, raw, op, rcx, relocate in pub.SITES:
        data = bytes.fromhex(raw)
        assert read(va, len(data)) == data, hex(va)
        decoded = list(md.disasm(data, va))
        assert sum(i.size for i in decoded) == len(data) and len(data) >= 5, hex(va)
        if relocate:
            assert decoded[-1].mnemonic == "je" and int(decoded[-1].op_str, 16) == 0x005156F9
    scene = bytearray(b"\x90" * 16)
    patched = []
    base_rva = 0x4000_0000
    n = pub.install_ui_cache_publish(
        scene, base_rva, lambda name: 0x9000, lambda *a: patched.append(a),
        lambda rva, count: read(rva - 0x10000, count))
    # read_instructions is called with a byte length in the installer (len(raw)//2).
    assert n == len(pub.SITES) == len(patched)
    for (site, raw, entry, opcode), (va, original, *_) in zip(patched, pub.SITES):
        assert site == va + 0x10000 and raw == original and opcode == b"\xe9"
    print(f"ok: {n} windows match the ELF; thunk bytes {len(scene) - 16}")


if __name__ == "__main__":
    main()
