"""GPU-free check of the drawable shader-instance owner (attach_ps5_shader_instance).

    py -3.12 tools/title-startup/tests/effects/test_ps5_shader_instance.py [ELF]

No staged PE is needed: the installer runs against the original ELF bytes (PE RVA = ELF VA +
0x10000), its two thunks are emitted into a synthetic scene-code cave, and Unicorn executes the
real patched bytes of ``0854A69A`` / ``0140455B`` with stubs at the IAT slots.

* 0854A69A, native byte clear: the original ``mov rcx, [0E3F52C8]`` is replayed (rip-relative
  relocation) and the stock store ``0854A6A1`` is reached; the owner is not called.
* native byte set + owner object: RCX = object at ``0854A6A1``; RAX ('meta' tag), R11 (resource
  map), RBX/R12-R15, RSP, RBP and flags unchanged; the owner received (image, R13, [RBP+8]).
* owner 0: the thunk stops on its UD2 before ``0854A6A1``.
* 0140455B, guard 0: ``01BCA490`` is entered with RSP-8 holding the original return word
  ``01404560`` and RDI/RSI/RDX intact (texfamily return admission still sees the stock caller);
  the guard received (image, R12, request, [RBP+8]). Guard nonzero: UD2 in the thunk.
"""

import struct
import sys
from pathlib import Path

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EFLAGS, UC_X86_REG_R11, UC_X86_REG_R12, UC_X86_REG_R13,
                               UC_X86_REG_R14, UC_X86_REG_R15, UC_X86_REG_RAX, UC_X86_REG_RBP,
                               UC_X86_REG_RBX, UC_X86_REG_RCX, UC_X86_REG_RDI, UC_X86_REG_RDX,
                               UC_X86_REG_RIP, UC_X86_REG_RSI, UC_X86_REG_RSP)

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from installers.effects import attach_ps5_shader_instance as owner  # noqa: E402
from installers.symbols import sym  # noqa: E402

PE_SHIFT = 0x10000
BASE = 0x1_4000_0000
CAVE = 0x0F80_0000           # synthetic scene-code RVA
IAT = {owner.EFFECT_EXPORT: 0x0F90_0000, owner.VIEW_EXPORT: 0x0F90_0008, owner.NATIVE_BYTE: 0x0F90_0010}
STUB = 0x0F90_1000           # owner stubs
NATIVE = 0x0F90_2000         # the exported byte


def elf_reader(elf):
    data = Path(elf).read_bytes()
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    segs = []
    for i in range(struct.unpack_from("<H", data, 0x38)[0]):
        p_type, _, off, vaddr, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * 56)
        if p_type == 1:
            segs.append((vaddr, off, filesz))

    def read(va, n):
        for vaddr, off, size in segs:
            if vaddr <= va < vaddr + size:
                return data[off + va - vaddr:off + va - vaddr + n]
        raise KeyError(hex(va))
    return read


def strip_avx(code):
    """Unicorn has no AVX: blank the ymm spills of _SAVE/_RESTORE and vzeroupper."""
    code = bytearray(code)
    for k in range(len(code) - 9):
        if code[k] == 0xC5 and code[k + 1] in (0xFE, 0x7E) and code[k + 2] in (0x7F, 0x6F) \
                and code[k + 4] == 0x24:
            code[k:k + 9] = b"\x90" * 9
    return bytes(code).replace(bytes.fromhex("c5f877"), b"\x90" * 3)


def build(elf):
    read = elf_reader(elf)
    scene = bytearray()
    patches = {}

    def read_instructions(rva, n):
        return read(rva - PE_SHIFT, n)

    def app_retarget(site, original, target, opcode):
        assert read(site - PE_SHIFT, len(original) // 2).hex() == original
        patches[site] = (opcode + struct.pack("<i", target - site - 5)).ljust(len(original) // 2, b"\x90")

    owner.install_shader_instance(scene, CAVE, IAT.__getitem__, app_retarget, read_instructions)
    assert set(patches) == {owner.FALLBACK + PE_SHIFT, owner.VIEW_CALL + PE_SHIFT}, patches
    return read, strip_avx(scene), patches


def machine(read, scene, patches, windows):
    mu = Uc(UC_ARCH_X86, UC_MODE_64)
    mu.mem_map(BASE, 0x1000_0000)
    for va, n in windows:
        mu.mem_write(BASE + va + PE_SHIFT, read(va, n))
    for site, raw in patches.items():
        mu.mem_write(BASE + site, raw)
    mu.mem_write(BASE + CAVE, scene)
    for slot, target in ((IAT[owner.EFFECT_EXPORT], STUB), (IAT[owner.VIEW_EXPORT], STUB + 0x10),
                         (IAT[owner.NATIVE_BYTE], NATIVE)):
        mu.mem_write(BASE + slot, struct.pack("<Q", BASE + target))
    mu.mem_write(BASE + STUB, b"\xc3")
    mu.mem_write(BASE + STUB + 0x10, b"\xc3")
    return mu


def run(mu, start, stop, regs, answer, stub):
    seen = []
    for r, v in regs.items():
        mu.reg_write(r, v)

    def hook(uc, address, size, _):
        if address == BASE + stub:
            seen.append(tuple(uc.reg_read(r) for r in (UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX,
                                                       UC_X86_REG_RCX)))
            uc.reg_write(UC_X86_REG_RAX, answer)
        if address == BASE + stop:
            uc.emu_stop()
    mu.hook_add(UC_HOOK_CODE, hook)
    try:
        mu.emu_start(start, 0, count=20000)
    except UcError:
        rip = mu.reg_read(UC_X86_REG_RIP)
        assert mu.mem_read(rip, 2) == b"\x0f\x0b", hex(rip)
        assert BASE + CAVE <= rip < BASE + CAVE + 0x10000, hex(rip)
        return "ud2", seen
    assert mu.reg_read(UC_X86_REG_RIP) == BASE + stop, hex(mu.reg_read(UC_X86_REG_RIP))
    return "stop", seen


def effect_cases(read, scene, patches):
    fallback = owner.FALLBACK
    store = fallback + 7
    place_ret = BASE + sym("ShaderInstancePlacementReturn") + PE_SHIFT
    frame = BASE + 0x0F00_0000
    instance = BASE + 0x0F10_0000
    default = 0x0E3F52C8

    def case(native, answer):
        mu = machine(read, scene, patches, ((fallback, 0x20),))
        mu.mem_write(BASE + NATIVE, bytes([native]))
        mu.mem_write(BASE + default + PE_SHIFT, struct.pack("<Q", 0x5151_0000))
        mu.mem_write(frame + 8, struct.pack("<Q", place_ret))
        mu.mem_write(instance, struct.pack("<II", 0xBD37F63E, 0x6D657461))
        regs = {UC_X86_REG_RSP: frame - 0x100, UC_X86_REG_RBP: frame, UC_X86_REG_R13: instance,
                UC_X86_REG_RAX: 0x6D657461, UC_X86_REG_R11: 0xAAAA_0000, UC_X86_REG_RBX: 0x1111,
                UC_X86_REG_R12: 0x2222, UC_X86_REG_R14: 0x3333, UC_X86_REG_R15: 0x4444,
                UC_X86_REG_RDX: 0x5555, UC_X86_REG_RSI: 0x6666, UC_X86_REG_RDI: 0x7777,
                UC_X86_REG_RCX: 0x8888, UC_X86_REG_EFLAGS: 0x246}
        end, seen = run(mu, BASE + fallback + PE_SHIFT, store + PE_SHIFT, regs, answer, STUB)
        if end == "stop":
            for r, v in regs.items():
                if r != UC_X86_REG_RCX:
                    assert mu.reg_read(r) == v, (r, hex(mu.reg_read(r)), hex(v))
        return end, mu.reg_read(UC_X86_REG_RCX), seen

    end, rcx, seen = case(0, 0xDEAD)
    assert (end, rcx, seen) == ("stop", 0x5151_0000, []), (end, hex(rcx), seen)
    end, rcx, seen = case(1, 0x7FF0_1234_0000)
    assert end == "stop" and rcx == 0x7FF0_1234_0000, (end, hex(rcx))
    assert seen and seen[0][:3] == (BASE, instance, place_ret), seen
    end, _, seen = case(1, 0)
    assert end == "ud2" and len(seen) == 1, (end, seen)
    print("shader instance effect: stock replay, served object and refusal arms ok")


def view_cases(read, scene, patches):
    call = owner.VIEW_CALL
    target = owner.VIEW_TARGET
    loop_ret = BASE + sym("ShaderInstanceViewReturnA") + PE_SHIFT
    frame = BASE + 0x0F00_0000
    texture, request = BASE + 0x0F10_0000, frame - 0x50

    def case(answer):
        mu = machine(read, scene, patches, ((call, 0x10),))
        mu.mem_write(frame + 8, struct.pack("<Q", loop_ret))
        rsp = frame - 0x78
        regs = {UC_X86_REG_RSP: rsp, UC_X86_REG_RBP: frame, UC_X86_REG_R12: texture,
                UC_X86_REG_RDI: texture, UC_X86_REG_RSI: request, UC_X86_REG_RDX: 0,
                UC_X86_REG_RBX: 0x1111, UC_X86_REG_R13: 0x2222, UC_X86_REG_R14: 0x3333,
                UC_X86_REG_R15: 0x4444, UC_X86_REG_RAX: 0x9999, UC_X86_REG_RCX: 0x6000}
        end, seen = run(mu, BASE + call + PE_SHIFT, target + PE_SHIFT, regs, answer, STUB + 0x10)
        if end == "stop":
            assert mu.reg_read(UC_X86_REG_RSP) == rsp - 8
            ret = struct.unpack("<Q", mu.mem_read(rsp - 8, 8))[0]
            assert ret == BASE + call + 5 + PE_SHIFT == BASE + 0x01404560 + PE_SHIFT, hex(ret)
            for r in (UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX, UC_X86_REG_RBX, UC_X86_REG_RBP,
                      UC_X86_REG_R12, UC_X86_REG_R13, UC_X86_REG_R14, UC_X86_REG_R15, UC_X86_REG_RAX):
                assert mu.reg_read(r) == regs[r], (r, hex(mu.reg_read(r)))
        return end, seen

    end, seen = case(0)
    assert end == "stop" and seen[0] == (BASE, texture, request, loop_ret), (end, seen)
    end, seen = case(1)
    assert end == "ud2" and len(seen) == 1, (end, seen)
    print("shader instance view guard: stock call with original return word, refusal arm ok")


def main():
    elf = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "_decomp/ps5-retail/eboot.elf")
    if not Path(elf).exists():
        elf = "D:/SkylineVice/_decomp/ps5-retail/eboot.elf"
    read, scene, patches = build(elf)
    effect_cases(read, scene, patches)
    view_cases(read, scene, patches)


if __name__ == "__main__":
    main()
