"""Offline check of the render-state AGC import installer. No GPU, no window, no execution of
emitted code: table vs boundary inventory and ELF bytes, thunk decode, installer retargets.

    py -3.12 -I tools/title-startup/tests/frame/test_ps5_render_state_imports.py
"""
from pathlib import Path as _P
import sys as _s
_S = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
          if (p / "tools/title-startup/installers").is_dir())
if str(_S) not in _s.path:
    _s.path.insert(0, str(_S))
import struct

from installers.frame import attach_ps5_render_state_imports as mod

ROOT = _P("D:/SkylineVice") if not (_S.parents[1] / "_decomp").exists() else _S.parents[1]
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BOUNDARY = ROOT / "target/wk-r71-kytybound/boundary.tsv"
IATS = {mod.EXPORT_BOUNDS: 0x3800, mod.EXPORT_SET_SH: 0x3808, mod.EXPORT_REFUSE: 0x3810}


def check_table(rows):
    assert len(rows) == 84, len(rows)
    owners = [row["owner"] for row in rows]
    assert owners.count("native") == 1 and owners.count("guard") == 80, owners
    native = next(row for row in rows if row["owner"] == "native")
    assert native["plt_va"] == 0x08F68F60 and native["name"] == "sceAgcCbSetShRegisterRangeDirect"
    assert native["nid"] == "n2fD4A+pb+g" and native["got_va"] == 0x0A3EB568
    # Independent literals: the three PLT entries attach_ps5_sync_primitives owns.
    skipped = {row["plt_va"]: row["name"] for row in rows if row["owner"] not in ("guard", "native")}
    assert skipped == {0x08F68F40: "sceAgcCbReleaseMem", 0x08F69000: "sceAgcAcbWaitRegMem",
                       0x08F691E0: "sceAgcDcbWaitRegMem"}, skipped
    assert all(row["owner"] == "attach_ps5_sync_primitives.py" for row in rows if row["plt_va"] in skipped)
    assert len({row["plt_va"] for row in rows}) == len(rows)
    assert all(row["module"] in mod.MODULES for row in rows)
    # PLT entries are 16 bytes apart and each has its own GOT slot.
    assert len({row["got_va"] for row in rows}) == len(rows)
    for row in rows:
        mod.check_stock(row, row["stock"])
        assert row["plt_va"] % 16 == 0


def check_elf(rows):
    read = mod._elf_reader(ELF)
    for row in rows:
        assert read(row["plt_va"], 16) == row["stock"], row["name"]
    # The mirror site of the diagnosis: store at 002E9C23, call at 002E9C78 into 08F68F60.
    assert read(0x002E9C23, 2) == bytes.fromhex("8933")
    call = read(0x002E9C78, 5)
    assert call[0] == 0xE8 and 0x002E9C78 + 5 + struct.unpack("<i", call[1:])[0] == 0x08F68F60


def check_generated(rows):
    if not BOUNDARY.exists():
        print("note: boundary.tsv absent, regeneration check skipped")
        return
    fresh = mod.generate_table(BOUNDARY, ELF)
    assert mod.format_table(fresh) == mod.format_table(rows), "committed table differs from the generator"


def decode(code, base):
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    return list(md.disasm(code, base))


def rip_target(insn):
    """Absolute target of a rip-relative memory operand or a direct branch."""
    text = insn.op_str
    if "rip" in text:
        disp = int(text.split("rip")[1].split("]")[0].replace(" ", ""), 16)
        return insn.address + insn.size + disp
    return int(text, 16)


def check_thunks(rows):
    base = 0x4000_0000
    for index, row in enumerate(rows):
        if row["owner"] not in ("guard", "native"):
            continue
        code = mod.emit_thunk(base, row, index, IATS)
        insns = decode(code, base)
        text = [f"{i.mnemonic} {i.op_str}" for i in insns]
        assert text[0].startswith("mov r11, qword ptr [rip") and rip_target(insns[0]) == IATS[mod.EXPORT_BOUNDS], text
        assert text[1] == "mov r11, qword ptr [r11]" and text[2] == "cmp rdi, qword ptr [r11]", text
        assert insns[3].mnemonic == "jb" and text[4] == "cmp rdi, qword ptr [r11 + 8]" and insns[5].mnemonic == "jae"
        stock = next(i for i in insns if i.mnemonic == "jmp" and rip_target(i) == row["got_va"] + mod.PE_SHIFT)
        assert rip_target(insns[3]) == rip_target(insns[5]) == stock.address
        before_stock = [i for i in insns if i.address < stock.address]
        lead = [i for i in before_stock if i.address > insns[5].address]
        if row["owner"] == "native":
            assert [f"{i.mnemonic} {i.op_str}" for i in lead][0] == "mov r8, qword ptr [rsp]"
            assert lead[1].mnemonic == "lea" and lead[1].op_str.startswith("r9") and rip_target(lead[1]) == 0
            assert lead[2].mnemonic == "jmp" and rip_target(lead[2]) == IATS[mod.EXPORT_SET_SH]
            assert code.endswith(b"\xff\x25" + struct.pack("<i", row["got_va"] + mod.PE_SHIFT - (base + len(code))))
        else:
            ops = [f"{i.mnemonic} {i.op_str}" for i in lead]
            assert ops[0] == "mov r8, rdi" and ops[1] == "mov rsi, qword ptr [rsp]", ops
            assert ops[2] == f"mov edi, {index:#x}" or ops[2] == f"mov edi, {index}", ops
            assert lead[3].op_str.startswith("rdx") and rip_target(lead[3]) == 0
            name_at = rip_target(lead[4]) - base
            assert lead[4].op_str.startswith("rcx")
            assert code[name_at:] == row["name"].encode() + b"\0", row["name"]
            assert lead[5].mnemonic == "jmp" and rip_target(lead[5]) == IATS[mod.EXPORT_REFUSE]
        base += len(code)


def check_installer(rows):
    read = mod._elf_reader(ELF)
    log, scene = [], bytearray()
    mod.install_render_state_imports(scene, 0x5000_0000, lambda name: IATS[name],
                                     lambda *args: log.append(args),
                                     lambda rva, n: read(rva - mod.PE_SHIFT, n), table=rows)
    owned = [row for row in rows if row["owner"] in ("guard", "native")]
    assert len(log) == len(owned) == 81, len(log)
    for (site, original, target, opcode), row in zip(log, owned):
        assert site == row["plt_va"] + mod.PE_SHIFT and original == row["stock"][:6].hex() and opcode == b"\xe9"
        assert 0x5000_0000 <= target < 0x5000_0000 + len(scene)
    # A changed stock byte is refused.
    bad = [dict(owned[0], stock=b"\x90" + owned[0]["stock"][1:])]
    try:
        mod.install_render_state_imports(bytearray(), 0, lambda name: IATS[name], lambda *a: None,
                                         lambda rva, n: read(rva - mod.PE_SHIFT, n), table=bad)
    except ValueError:
        pass
    else:
        raise AssertionError("modified PLT bytes accepted")
    # A row claiming an entry an earlier installer owns is refused.
    stolen = [dict(next(row for row in rows if row["plt_va"] == 0x08F68F40), owner="guard")]
    try:
        mod.install_render_state_imports(bytearray(), 0, lambda name: IATS[name], lambda *a: None,
                                         lambda rva, n: read(rva - mod.PE_SHIFT, n), table=stolen)
    except ValueError:
        pass
    else:
        raise AssertionError("earlier-owned PLT entry accepted")
    return len(scene)


def check_rust_names():
    src = (_S.parents[1] / "crates/skylinevice-arena-host/src/abi/startup_render_state_imports.rs").read_text(encoding="utf-8")
    for export in mod.EXPORTS:
        assert f"{export.decode()}" in src, export
    assert "console import {name} reached on the native render state from {site:08X}" in src


def main():
    rows = mod.load_table()
    check_table(rows)
    check_elf(rows)
    check_generated(rows)
    check_thunks(rows)
    size = check_installer(rows)
    check_rust_names()
    print(f"ok: {len(rows)} table rows, {size} thunk bytes")


if __name__ == "__main__":
    main()
