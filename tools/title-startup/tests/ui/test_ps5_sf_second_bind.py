"""r249: the secondary Scaleform texture bind taps (ops 13 / 14), GPU-free.

    py -3.12 tools/title-startup/tests/ui/test_ps5_sf_second_bind.py

Checks the two new hook sites of attach_ps5_sf_publish against independent
literals read from the retail ELF (the second 01A22D20 call of 01A1FFA0 and its
return), the block they sit in, and the thunks the installer builds for them.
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

# Independent literals (ELF VA, stock bytes), read from the retail ELF.
BIND_VA, BIND_RAW = 0x01A21919, "e802140000"            # call 01A22D20 (secondary)
DONE_VA, DONE_RAW = 0x01A2191E, "410fb6cd498b4628"      # movzx ecx,r13b; mov rax,[r14+28]
CALLEE = 0x01A22D20                                      # BindRetailScaleformTexturePlanes
BLOCK = (
    (0x01A21896, "4d8bb424989b0000"),   # mov r14,[r12+9B98]: the secondary wrapper
    (0x01A2189E, "4d85f6"),             # test r14,r14
    (0x01A218A1, "0f84ba000000"),       # je 01A21961: no secondary, block skipped
    (0x01A218BB, "0fbfb1e6000000"),     # movsx esi,word [rcx+0E6]: first slot
    (0x01A218C4, "397010"),             # cmp [rax+10],esi (slot count bound)
    (0x01A218D2, "488b85d8feffff"),     # mov rax,[rbp-128]
    (0x01A218EC, "488b4018"),           # mov rax,[rax+18]
    (0x01A218F0, "440fb77818"),         # movzx r15d,word [rax+18]: sampler control
    (0x01A218FC, "48397a10"),           # owner check against [[HAL'+2560]+9E80]
    (0x01A21909, "4c89f7"),             # mov rdi,r14
    (0x01A2190C, "6641898c5e98000000"), # word [r14+98+2*idx] = slot word
    (0x01A2194D, "41898424509b0000"),   # [HAL+9B50] = derived sampler dword
    (0x01A20C99, "410fbae508"),         # bt r13d,8 (after the fill bind 01A204F2)
    (0x01A20C9E, "0f82f20b0000"),       # jb 01A21896
    (0x01A2199D, "e902f3ffff"),         # jmp 01A20CA4 (back before op 0 / op 5)
    (0x01A204F2, "e829280000"),         # the fill bind (op 4) to the same callee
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
    assert read(BIND_VA, 5) == bytes.fromhex(BIND_RAW)
    call, = md.disasm(read(BIND_VA, 5), BIND_VA)
    assert call.mnemonic == "call" and int(call.op_str, 16) == CALLEE
    assert read(DONE_VA, 8) == bytes.fromhex(DONE_RAW)
    assert [i.size for i in md.disasm(read(DONE_VA, 8), DONE_VA)] == [4, 4]
    for va, raw in BLOCK:
        assert read(va, len(raw) // 2) == bytes.fromhex(raw), f"{va:#x}"


def test_symbols_and_sites():
    assert sym("BindRetailScaleformSecondaryTexturePlanes") == BIND_VA
    assert sym("CaptureScaleformCompletedSecondaryTextureBind_inline") == DONE_VA
    assert sym("SfPublishSitesSite8") == CALLEE
    ops = dict(zip(sf.OP_IDS, sf.SITES, strict=True))
    assert ops[13] == (BIND_VA, BIND_RAW, CALLEE)
    assert ops[14] == (DONE_VA, DONE_RAW, None)
    # the op-4 / op-9 pair is unchanged
    assert ops[4][:2] == (0x01A204F2, "e829280000") and ops[9][:2] == (0x01A204F7, "410fb6cf498b4628")
    # no overlap with any other publication window or anchor
    spans = [(va, va + len(raw) // 2) for va, raw in sf.WINDOWS + sf.ANCHORS]
    for va, raw in ((BIND_VA, BIND_RAW), (DONE_VA, DONE_RAW)):
        hits = [s for s in spans if s[0] < va + len(raw) // 2 and va < s[1]]
        assert hits == [(va, va + len(raw) // 2)], (hex(va), hits)


def _decode(op, va, raw, callee):
    entry, iats = 0x0F00_0000, {"bridge": 0x0E00_0000, "plane": 0x0E00_0008}
    code = bytes(sf.build_tap(entry, op, va, raw, callee, iats).finish())
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    ins = list(md.disasm(code, entry))
    assert sum(i.size for i in ins) == len(code)
    return ins, iats


def _rip_target(i):
    disp = struct.unpack_from("<i", i.bytes, i.size - 4)[0]
    return i.address + i.size + disp


def test_thunks():
    for op, va, raw, callee in ((13, BIND_VA, BIND_RAW, CALLEE), (14, DONE_VA, DONE_RAW, None)):
        ins, iats = _decode(op, va, raw, callee)
        text = [(i.mnemonic, i.op_str) for i in ins]
        assert ("mov", f"esi, {op:#x}") in text, text
        assert ("mov", "rcx, rbp") in text                     # frame = the 01A1FFA0 rbp
        calls = [i for i in ins if i.mnemonic == "call"]
        assert len(calls) == 1 and _rip_target(calls[0]) == iats["bridge"]
        jmps = [i for i in ins if i.mnemonic == "jmp"]
        assert len(jmps) == 1
        if callee is None:
            # replay movzx/mov, then continue at 01A21926
            tail = ins[ins.index(jmps[0]) - 2:ins.index(jmps[0])]
            assert b"".join(bytes(i.bytes) for i in tail) == bytes.fromhex(raw)
            assert int(jmps[0].op_str, 16) == DONE_VA + 8 + PE
        else:
            # tail transfer to 01A22D20 with the original return word 01A2191E
            j = ins.index(jmps[0])
            push, lea, xchg = ins[j - 3:j]
            assert push.mnemonic == "push" and lea.mnemonic == "lea" and xchg.mnemonic == "xchg"
            assert _rip_target(lea) == BIND_VA + 5 + PE
            assert int(jmps[0].op_str, 16) == CALLEE + PE
        assert ins[-1].mnemonic == "ud2"


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
