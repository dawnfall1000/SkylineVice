"""Offline byte/decode check of the sync call-site installer. No GPU, no window,
no execution of emitted code: ELF/PE bytes, import targets, thunk decode.

    py -3.12 -I tools/title-startup/tests/frame/test_ps5_sync_primitives.py
"""
from pathlib import Path as _P
import sys as _s
_S = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
          if (p / "tools/title-startup/installers").is_dir())
if str(_S) not in _s.path:
    _s.path.insert(0, str(_S))
import struct
from installers.frame.attach_ps5_sync_primitives import SITES, emit_site, install_sync_primitives
from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import observations

ELF_PATH = None
ROOT = _P("D:/SkylineVice") if not (_S.parents[1] / "_decomp").exists() else _S.parents[1]


def main():
    global ELF_PATH
    ELF_PATH = ROOT / "_decomp/ps5-retail/eboot.elf"
    ranges = [(va, 5) for va, *_ in SITES]
    want = [bytes.fromhex(b) for _, b, _, _ in SITES]
    for path, elf in ((ROOT / "_decomp/ps5-retail/eboot.elf", True),
                      (ROOT / "target/ps5-boot-current/retail.exe", False)):
        assert observations(path, elf, ranges) == want, path
    for (va, b, kind, imp), raw in zip(SITES, want):
        assert raw[0] == 0xE8 and (va + 5 + struct.unpack("<i", raw[1:])[0]) & 0xFFFFFFFF == imp, hex(va)
    assert len({va for va, *_ in SITES}) == len(SITES)
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    for site in SITES:
        code = bytes(emit_site(0x4000_0000, site, 0x3800))
        text = [f"{i.mnemonic} {i.op_str}" for i in md.disasm(code, 0x4000_0000)]
        assert any(t.startswith("mov edx, ") for t in text)
        assert text[-1].strip() == "ud2", text[-3:]
    # installer calls app_retarget once per site, reading stock bytes
    log, scene = [], bytearray()
    ref = ROOT / "target/ps5-boot-current/retail.exe"
    def read_bytes(rva, n):
        return observations(ref, False, [(rva - 0x10000, n)])[0]
    install_sync_primitives(scene, 0x5000_0000, lambda name: 0x3800,
                            lambda *a: log.append(a), read_bytes)
    from installers.frame import attach_ps5_acb_sites as _acb  # r23-p3 appends the ACB stream + encoder entry
    assert len(log) == len(SITES) + len(_acb.ACB_SITES) + 1 and len(scene) > 0, (len(log), len(SITES))
    # r22-p4: installer kind codes must match the owner's K_* constants.
    import re
    from installers.frame import attach_ps5_sync_primitives as mod
    src = (_S.parents[1] / "crates/sv-frame/src/startup_sync_owner.rs").read_text(encoding="utf-8")
    for name in ("K_ACQUIRE", "K_EVENT", "K_RELEASE", "K_WAIT_REG_MEM", "K_WAIT_SAFE", "K_STALL",
                 "K_SET_ENGINE", "K_EOP_ADDRESS", "K_EOP_DATA", "K_ACB_EVENT", "K_ACB_ACQUIRE",
                 "K_ACB_WAIT_REG_MEM"):
        rust = int(re.search(rf"pub const {name}: u32 = (\d+);", src).group(1))
        assert getattr(mod, name) == rust, name
    acb = {va: kind for va, _, kind, _ in SITES if kind >= 10}
    assert acb[0x253BA5] == mod.K_ACB_EVENT and acb[0x253BC0] == mod.K_ACB_ACQUIRE
    assert sum(1 for k in acb.values() if k == mod.K_ACB_WAIT_REG_MEM) == 4
    # r23-p3: the rest of the ACB stream (attach_ps5_acb_sites).
    from installers.frame import attach_ps5_acb_sites as acb_mod
    for name in ("K_ACB_DISPATCH_ENTRY", "K_ACB_DISPATCH_RAW", "K_ACB_WRITE_DATA", "K_ACB_JUMP",
                 "K_ACB_SUBMIT", "K_ACB_COND_EXEC"):
        rust = int(re.search(rf"pub const {name}: u32 = (\d+);", src).group(1))
        assert getattr(acb_mod, name) == rust, name
    extra = {va: kind for va, _, kind, _ in acb_mod.ACB_SITES}
    assert len(extra) == len(acb_mod.ACB_SITES) == 187 and not set(extra) & {va for va, *_ in SITES}
    assert sum(1 for k in extra.values() if k == acb_mod.K_ACB_WAIT_REG_MEM) == 9  # 13 waits in all
    assert 0x634EF6D not in extra and 0x851DCC9 not in extra and 0x851DCE3 not in extra
    for va, b, k, imp in acb_mod.ACB_SITES:
        assert acb_mod.ACB_IMPORTS[k] == imp, hex(va)
        assert observations(ELF_PATH, True, [(va, 5)])[0] == bytes.fromhex(b), hex(va)
    assert observations(ELF_PATH, True, [(acb_mod.ENCODER_ENTRY, 8)])[0] == bytes.fromhex(acb_mod.ENCODER_PROLOGUE)
    entry = bytes(acb_mod.emit_encoder_entry(0x4000_0000, 0x3800))
    text = [f"{i.mnemonic} {i.op_str}" for i in md.disasm(entry, 0x4000_0000)]
    assert text[-1].strip() == "ud2" and any(t.startswith("ret") for t in text)
    assert any(t.startswith("mov ecx, ") for t in text)
    print(f"ok: {len(SITES)} sites, {len(scene)} thunk bytes")


if __name__ == "__main__":
    main()
