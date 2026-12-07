"""Opt-in row-180-only diagnostic at the two shadowZCM effect loads."""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_p5_shadowzcm_guard",)
OWNER_RETURN = sym("Row180P5ShadowzcmOwnerReturn")
LOOKUP = sym("LookupOrRegisterRetailTechniqueGroup")
WINDOWS = {
    sym("Row180P5ShadowzcmWindowsSite3"): "4c8b30e821b6eff9",
    sym("Row180P5ShadowzcmWindowsSite4"): "4c8b30e865b5eff9",
}
ANCHORS = {
    sym("Row180P5ShadowzcmAnchorsSite5"): "e8455df5ff",
    sym("Row180P5ShadowzcmAnchorsSite6"): "488b0521b1a105",
    sym("Row180P5ShadowzcmAnchorsSite7"): "488b0577b0a1054c8d7db0c5f857c0bfe9170309c4c1781107",
}


def install_row180_p5_shadowzcm(scene_code, scene_code_rva, export_iat_rva,
                               app_retarget, read_instructions, *, enable=False):
    if not enable:
        return
    for elf, text in (WINDOWS | ANCHORS).items():
        expected = bytes.fromhex(text)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row180 shadowZCM bytes at ELF {elf:#010x}")
    iats = {"guard": export_iat_rva(EXPORTS[0])}
    pending, blob = [], bytearray()
    for elf, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(blob)
        t = _Thunk(base, _pe(elf), raw, iats)
        t.rel("4c8d15", _pe(OWNER_RETURN))  # r10 = exact row-180 return PC
        t.emit("4c395508")                 # cmp [rbp+8],r10
        t.rel("0f85", "stock")
        t.emit("4889c2" "31c9" "4885c0")  # rdx=wrapper, rcx=0, test wrapper
        t.rel("0f84", "classify")
        t.emit("4c8b30" "4c89f1")         # original load into r14 (SysV nonvolatile), rcx=effect
        t.at("classify")
        t.emit("488b7508")                 # rsi=caller
        t.image()
        t.call("guard")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.rel("e9", "lookup")              # original load already executed
        t.at("stock")
        t.restore()
        t.emit("4c8b30")                   # same original AV if an unrelated caller has no wrapper
        t.at("lookup")
        t.emit("50")
        t.rel("488d05", _pe(elf + len(t.original)))
        t.emit("48870424")                 # original return word, RAX and flags preserved
        t.rel("e9", _pe(LOOKUP))
        blob.extend(t.finish())
        pending.append((_pe(elf), raw, base, b"\xe9"))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(blob)
