"""One opt-in producer arm for the stage-3 uniform, with stock replay and retirement."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_stage3_seeded_uniform",)
PRODUCE = 0x02C1F3B7
RETIRE = 0x0330C590
GUARD = 0x0008EB34
REJOIN = 0x02C1F398
WINDOWS = (
    (PRODUCE, "448a7d104989fe"),  # mov r15b,[rbp+10]; mov r14,rdi
    (RETIRE, "488d0519ed0c07"),  # lea rax,[stock deleting vtable]
    (GUARD, "4883c2184889d6"),  # non-null F slot -> &[shell+18]
)
ANCHORS = (
    (0x02C1F392, "837f0800741f"),  # cold vs already initialized
    (REJOIN, "488b03483b45d00f857a0400004489e0"),
    (0x03113EAA, "488d3dd726b4094c8d85d0fdffffba1000000031c941b9040100006a00e8a4b4b0ff4883c410"),
    (0x03113E6C, "4c8d355527b409ba000200004889de4c89f7e8bd39e505"),
    (0x0330C6B4, "e8d7feffff"),
    (0x0008EB2F, "4885d27407"),  # stock null branch bypasses guard
    # w2-12: the source frame, unchanged engine bind and original false exit.
    (0x02F2EB2F, "4c8d6d90498d4424604d89b424e8020000498dbc2470030000"),
    (0x02F2EB84, "e8e707cfff4883c410"),
    (0x02F30FA9, "488d1500a44a07"),              # same constant-object vtable as stage 3
    (0x02F310C8, "48899770030000"),              # install it at owner+0x370
    (0x0092FC54, "498d8d70030000"),
    (0x009302E3, "498d8d70030000"),
    (0x02C1F63A, "4531e4e956fdffff"),
)


def thunk(base, site, raw, iat):
    t = _Thunk(base, _pe(site), raw, {"seeded_uniform": iat})
    t.emit("4889d6" if site == GUARD else "4889fe")  # record in RSI
    t.emit("ba" + {PRODUCE: "00000000", RETIRE: "01000000", GUARD: "02000000"}[site])
    t.emit("488b8c24000200004989e8")  # RCX=_SAVE pointer, R8=guest RBP
    t.image()
    t.call("seeded_uniform")
    t.emit("85c0")
    t.rel("0f84", "stock")
    if site == PRODUCE:
        t.emit("83f803")
        t.rel("0f84", "failed")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.emit("41bc01000000")  # R12D is the stock return-value carrier.
        t.resume(REJOIN)         # keep the stock canary and register unwind
        t.at("failed")
        t.restore()
        t.resume(0x02C1F63A)     # w2-12: stock xor r12d,r12d then epilogue
    else:
        t.rel("e9", "reject")
    t.at("stock")
    t.restore()
    t.replay(3, 7) if site == RETIRE else t.replay()
    return t.finish()


def install_seeded_uniform(scene_code, scene_rva, export_iat_rva, app_retarget, read_bytes, *, enable=False):
    # The indexed F reader is guarded; the sibling auto/compute consumers still
    # need closure before this can be enabled in the normal profile.
    if not enable:
        return 0
    for site, raw in WINDOWS + ANCHORS:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected stage3 seeded uniform bytes at ELF {site:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    code, patches = bytearray(), []
    for site, raw in WINDOWS:
        base = scene_rva + len(scene_code) + len(code)
        code.extend(thunk(base, site, raw, iat))
        patches.append((_pe(site), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
