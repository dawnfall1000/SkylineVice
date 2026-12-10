"""Input boundary checks: stock bytes against the retail ELF, installer output, and the emitted x64
executed natively against a stub ``sv_input`` (machine code recorder), no title launch."""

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


import ctypes as C
import struct

import installers.input.attach_ps5_input as edge

ROOT = _SV_ROOT
def _main_checkout():
    import subprocess
    common = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--git-common-dir"],
                            capture_output=True, text=True, check=True).stdout.strip()
    return (ROOT / common).resolve().parent


ELF = next(p for p in (ROOT / "_decomp/ps5-retail/eboot.elf",
                       _main_checkout() / "_decomp/ps5-retail/eboot.elf") if p.exists())
SCENE, IAT = 0x10010000, 0x10020000


def elf_reader(data):
    phoff, = struct.unpack_from("<Q", data, 32)
    entsize, count = struct.unpack_from("<HH", data, 54)
    loads = [struct.unpack_from("<IIQQQQ", data, phoff + entsize * i) for i in range(count)]

    def read(rva, size):
        va = rva - edge._PE_SHIFT
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return data[offset + va - start:offset + va - start + size]
        raise ValueError(f"not file-backed: {va:#x}")
    return read


def install(read):
    scene, iats, patches = bytearray(), {}, {}

    def patch(site, stock, entry, opcode):
        assert read(site, 5) == bytes.fromhex(stock)
        assert site not in patches, hex(site)
        assert opcode == b"\xe8"
        patches[site] = entry

    entries = edge.install_input(scene, SCENE,
                                 lambda name: iats.setdefault(name, IAT + 8 * len(iats)), patch, read)
    return scene, iats, patches, entries


def native_run(scene, iats, patches, entries):
    """Place stubs, give every export a recording x64 body, call each retargeted site's stub."""
    k32 = C.WinDLL("kernel32", use_last_error=True)
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_uint32, C.c_uint32]
    mem = k32.VirtualAlloc(None, 0x10000, 0x3000, 0x40)
    assert mem
    # layout: stubs at +0, per-export recorder at +0x1000 + 0x40*i, IAT at +0x4000, record at +0x5000
    stub_base, iat_base, rec_base = mem, mem + 0x4000, mem + 0x5000
    buf = (C.c_ubyte * 0x10000).from_address(mem)

    def rebase(iat_rva):
        return iat_base + (iat_rva - IAT)

    # stubs were encoded for SCENE/IAT rvas: re-encode with the same displacement into our block
    code = bytearray()
    for index, stub in enumerate(entries):
        entry_off = entries[stub] - SCENE
        assert scene[entry_off:entry_off + 2] == b"\xff\x25"
        disp, = struct.unpack_from("<i", scene, entry_off + 2)
        iat_rva = entries[stub] + 6 + disp
        # relocated displacement
        new_disp = rebase(iat_rva) - (stub_base + entry_off + 6)
        code_stub = b"\xff\x25" + struct.pack("<i", new_disp) + b"\xcc\xcc"
        buf[entry_off:entry_off + 8] = code_stub
    names = {iat_rva: name for name, iat_rva in iats.items()}
    keyed = {symbol: key for key, symbol in edge.STUBS.values()}
    # recorder i: store rdi,rsi,rdx,rcx and an id at rec+0x40*i, return 0x1000+i
    for i, (iat_rva, name) in enumerate(sorted(names.items())):
        body = bytearray()
        rec = rec_base + 0x40 * i
        for off, regmov in ((0, b"\x48\xa3"),):
            pass
        # mov rax, imm64 (record addr); mov [rax], rdi; mov [rax+8], rsi; mov [rax+16], rdx; mov [rax+24], rcx
        body += b"\x49\xbb" + struct.pack("<Q", rec)            # mov r11, rec
        body += b"\x49\x89\x3b"                                  # mov [r11], rdi
        body += b"\x49\x89\x73\x08"                              # mov [r11+8], rsi
        body += b"\x49\x89\x53\x10"                              # mov [r11+16], rdx
        body += b"\x49\x89\x4b\x18"                              # mov [r11+24], rcx
        body += b"\x49\xff\x43\x20"                              # inc qword [r11+32]
        body += b"\xb8" + struct.pack("<I", 0x1000 + i) + b"\xc3"  # mov eax, id; ret
        off = 0x1000 + 0x40 * i
        buf[off:off + len(body)] = body
        slot = iat_base + (iat_rva - IAT)
        C.c_uint64.from_address(slot).value = mem + off
    # MS-ABI -> SysV trampoline: rcx,rdx,r8,r9 -> rdi,rsi,rdx,rcx; target in [rsp+0x28 slot] via rax
    tramp = bytearray()
    tramp += b"\x57\x56"                                         # push rdi; push rsi
    tramp += b"\x48\x83\xec\x28"                                 # sub rsp,0x28
    tramp += b"\x48\x89\xcf\x48\x89\xd6\x4c\x89\xc2\x4c\x89\xc9"  # mov rdi,rcx; rsi,rdx; rdx,r8; rcx,r9
    tramp += b"\xff\x54\x24\x60"                                 # call [rsp+0x60] (5th MS arg = target)
    tramp += b"\x48\x83\xc4\x28\x5e\x5f\xc3"
    toff = 0x2000
    buf[toff:toff + len(tramp)] = tramp
    call = C.CFUNCTYPE(C.c_int32, C.c_uint64, C.c_uint64, C.c_uint64, C.c_uint64, C.c_uint64)(mem + toff)

    results = {}
    for site, entry in patches.items():
        stub_off = entry - SCENE
        before = C.c_uint64.from_address(rec_base).value
        ret = call(0x1111, 0x2222, 0x3333, 0x4444, stub_base + stub_off)
        results[site] = ret
    # every stub reached its own export: return id matches the export slot
    by_stub = {}
    for site, entry in patches.items():
        by_stub.setdefault(entry, set()).add(results[site])
    assert all(len(v) == 1 for v in by_stub.values()), by_stub
    assert len({next(iter(v)) for v in by_stub.values()}) == len(by_stub)
    # arguments reached the recorders unchanged
    for i in range(len(names)):
        rec = rec_base + 0x40 * i
        a = [C.c_uint64.from_address(rec + 8 * k).value for k in range(4)]
        count = C.c_uint64.from_address(rec + 32).value
        assert a == [0x1111, 0x2222, 0x3333, 0x4444] and count >= 1, (i, a, count)
    return len(by_stub)


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--elf", type=_SV_Path, default=ELF)
    args = parser.parse_args()
    read = elf_reader(args.elf.read_bytes())
    spans = sorted((s, s + 5) for s, _, _ in edge.PATCHES)
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:])), "call windows overlap"
    assert len({s for s, _, _ in edge.PATCHES}) == len(edge.PATCHES)
    for site, stock, stub in edge.PATCHES:
        data = read(edge._pe(site), 5)
        assert data == bytes.fromhex(stock), hex(site)
        assert site + 5 + struct.unpack_from("<i", data, 1)[0] == stub, hex(site)
    for site, stock in edge.ANCHORS:
        assert read(edge._pe(site), len(stock) // 2) == bytes.fromhex(stock), hex(site)
    out = install(read)
    again = install(read)
    assert out[0] == again[0] and out[2] == again[2]
    assert len(out[1]) == len(edge.STUBS) == len(edge.EXPORTS)
    assert len(out[2]) == len(edge.SITES) == 32
    stubs = native_run(*out)
    print(f"{len(edge.PATCHES)} call sites match the retail ELF and target their import stub; "
          f"{len(out[0])} stub bytes; {stubs} stubs executed against the recording sv_input stub; "
          "arguments and results pass through unchanged", flush=True)


if __name__ == "__main__":
    main()
