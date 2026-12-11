"""r295: the Scaleform texture bind is recorded at the primitive 01A22D20, GPU-free.

    py -3.12 tools/title-startup/tests/ui/test_ps5_sf_bind_primitive.py

Checks against independent literals read from the retail ELF: the entry hook
(op 15) on the prologue of BindRetailScaleformTexturePlanes 01A22D20, the three
call routes that reach it from DrawRetailUiPreparedPrimitiveBatches 01A1FFA0
(fill bind 01A204F2, secondary bind 01A21919, fill object vslot 3 at 01A217AD ->
BindRetailScaleformTextureFill 01A1F850 -> 01A1F8F3 / 01A1F99A), that the per-call-site
rows of r124 / r249 (ops 4, 9, 13, 14) are gone and their windows stay stock,
and the thunk the installer builds for the entry.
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

import struct

import capstone
import installers.ui.attach_ps5_sf_publish as sf
from installers.symbols import sym

PE = 0x10000
ELF = _SV_ROOT / "_decomp/ps5-retail/eboot.elf"
if not ELF.is_file():  # worktree without the local dump: the canonical checkout's
    ELF = _SV_Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")

# Independent literals (llvm-objdump of the retail ELF).
ENTRY_VA = 0x01A22D20
PROLOGUE = "554889e54157415641554154534883ec38"   # push rbp/mov rbp,rsp/push r15..rbx/sub rsp,38
ENTRY_RAW = "554889e54157"                         # the replayed window: 3 whole instructions
ENTRY_BODY = (
    (0x01A22D35, "4989f8"),              # mov r8,rdi        (wrapper)
    (0x01A22D38, "488975a8"),            # mov [rbp-58],rsi  (first slot)
    (0x01A22D3C, "48897dd0"),            # mov [rbp-30],rdi  (guard B/C read the wrapper here)
    (0x01A22DE4, "41807845" "00"),       # cmp byte [r8+45],0 (plane count)
    (0x01A22E2D, "410fb79c4098000000"),  # movzx ebx,word [r8+98+2*(first+i)] (slot word)
    (0x01A22F99, "42ff542a50"),          # call [rdx+r13+50]: provider of a dynamic plane
    (0x01A22FA2, "4989c4"),              # mov r12,rax: provider record -> guard B/C R12
    (0x01A22FC5, "4531e4"),              # xor r12d,r12d: no provider record -> guard C
    (0x01A22FCD, "49c7809800000000000000"),  # zero the four authored words
)
REMOVED = (
    (0x01A204F2, "e829280000"),          # op 4: call 01A22D20 (fill bind)
    (0x01A204F7, "410fb6cf498b4628"),    # op 9: its completion
    (0x01A21919, "e802140000"),          # op 13: call 01A22D20 (secondary bind)
    (0x01A2191E, "410fb6cd498b4628"),    # op 14: its completion
)
ROUTE = (
    (0x01A20C8A, "0f89ea0a0000"),        # jns 01A2177A: [r12+1220] fill-object route
    (0x01A2177A, "498b8c2408120000"),    # mov rcx,[r12+1208]
    (0x01A21782, "488b3cc1"),            # mov rdi,[rcx+rax*8]: the fill object
    (0x01A217AD, "ff5018"),              # call [rax+18]: vslot 3 = 01A1F850
    (0x01A217B0, "4c8b9548ffffff"),      # its return
    (0x01A1F850, "554889e541574156"),    # BindRetailScaleformTextureFill
    (0x01A1F8B2, "0fbfb140010000"),      # movsx esi,[rcx+140]: first slot of wrapper A
    (0x01A1F8EA, "664589ac5c98000000"),  # word [r12+98+2*idx] = authored word
    (0x01A1F8F3, "e828340000"),          # call 01A22D20 (wrapper A = [fill+8])
    (0x01A1F959, "0fbfb14a010000"),      # movsx esi,[rcx+14A]: first slot of wrapper B
    (0x01A1F99A, "e881330000"),          # call 01A22D20 (wrapper B = [fill+10])
    (0x01A1F928, "4189870889" "0000"),   # [rdx'+8908] = sampler dword (rdx' = HAL+1248 -> HAL+9B50)
)


def elf_reader():
    data = ELF.read_bytes()
    phoff, = struct.unpack_from("<Q", data, 0x20)
    count, = struct.unpack_from("<H", data, 0x38)
    segments = []
    for i in range(count):
        kind, _, offset, vaddr, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + 56 * i)
        if kind == 1:
            segments.append((vaddr, offset, filesz))

    def read(va, n):
        for vaddr, offset, filesz in segments:
            if vaddr <= va and va + n <= vaddr + filesz:
                return data[offset + va - vaddr:offset + va - vaddr + n]
        raise AssertionError(f"ELF VA {va:#x} outside the loaded segments")
    return read


def test_stock_bytes():
    read = elf_reader()
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    assert read(ENTRY_VA, len(PROLOGUE) // 2) == bytes.fromhex(PROLOGUE)
    window = list(md.disasm(read(ENTRY_VA, 6), ENTRY_VA))
    assert [(i.mnemonic, i.op_str) for i in window] == [("push", "rbp"), ("mov", "rbp, rsp"), ("push", "r15")]
    for va, raw in ENTRY_BODY + REMOVED + ROUTE:
        assert read(va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
    for va in (0x01A204F2, 0x01A21919, 0x01A1F8F3, 0x01A1F99A):
        call, = md.disasm(read(va, 5), va)
        assert call.mnemonic == "call" and int(call.op_str, 16) == ENTRY_VA, hex(va)


def test_sites():
    assert sym("SfPublishSitesSite8") == ENTRY_VA
    ops = dict(zip(sf.OP_IDS, sf.SITES, strict=True))
    assert ops[15] == (ENTRY_VA, ENTRY_RAW, None)
    assert not {4, 9, 13, 14} & set(sf.OP_IDS)
    removed = {va for va, _ in REMOVED}
    assert not removed & {va for va, _, _ in sf.SITES}
    assert all(callee != ENTRY_VA for _, _, callee in sf.SITES)   # no tail transfer into 01A22D20 is left
    # the entry window overlaps nothing else this installer checks or patches
    spans = [(va, va + len(raw) // 2) for va, raw in sf.WINDOWS + sf.ANCHORS]
    spans += [(cut, cut + len(raw) // 2) for _, cut, raw, _ in sf.CONTEXT_GUARDS]
    hits = [s for s in spans if s[0] < ENTRY_VA + 6 and ENTRY_VA < s[1]]
    assert hits == [(ENTRY_VA, ENTRY_VA + 6)], hits


def test_install_patches_the_entry_and_leaves_the_call_sites_stock():
    read = elf_reader()
    patches = []
    scene = bytearray()
    n = sf.install_sf_publish(scene, 0x0F00_0000, lambda name: 0x0E00_0000 + 8 * len(name),
                              lambda *p: patches.append(p), lambda rva, size: read(rva - PE, size))
    assert n == len(patches) == len(sf.SITES) + len(sf.CONTEXT_GUARDS)
    patched = {rva for rva, *_ in patches}
    assert ENTRY_VA + PE in patched
    assert not {va + PE for va, _ in REMOVED} & patched
    # a corrupted prologue is refused before anything is written
    def corrupt(rva, size):
        data = bytearray(read(rva - PE, size))
        if rva == ENTRY_VA + PE:
            data[3] ^= 1
        return bytes(data)
    scene, patches = bytearray(), []
    try:
        sf.install_sf_publish(scene, 0, lambda _: 0, lambda *p: patches.append(p), corrupt)
    except ValueError:
        assert not scene and not patches
    else:
        raise AssertionError("corrupted 01A22D20 prologue accepted")


def _rip_target(i):
    disp = struct.unpack_from("<i", i.bytes, i.size - 4)[0]
    return i.address + i.size + disp


def test_entry_thunk():
    entry, iats = 0x0F00_0000, {"bridge": 0x0E00_0000, "plane": 0x0E00_0008}
    code = bytes(sf.build_tap(entry, 15, ENTRY_VA, ENTRY_RAW, None, iats).finish())
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    ins = list(md.disasm(code, entry))
    assert sum(i.size for i in ins) == len(code)
    text = [(i.mnemonic, i.op_str) for i in ins]
    assert ("mov", "esi, 0xf") in text, text
    calls = [i for i in ins if i.mnemonic == "call"]
    assert len(calls) == 1 and _rip_target(calls[0]) == iats["bridge"]
    jmps = [i for i in ins if i.mnemonic == "jmp"]
    assert len(jmps) == 1
    # the bridge runs with RDI/RSI saved; then the prologue is replayed on the real
    # stack and the function continues at 01A22D26 (push r14)
    j = ins.index(jmps[0])
    assert b"".join(bytes(i.bytes) for i in ins[j - 3:j]) == bytes.fromhex(ENTRY_RAW)
    assert int(jmps[0].op_str, 16) == ENTRY_VA + 6 + PE
    assert ins[-1].mnemonic == "ud2"


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
