"""Notify the plugin host after the stock Scaleform child attachment succeeds."""

import struct

from installers.symbols import pe_sym


EXPORT = b"skylinevice_plugin_ui_after_attach"
MOV_RESULT = bytes.fromhex("4189c7")  # mov r15d,eax
TEST_FLAGS = bytes.fromhex("41f6c604")  # test r14b,4
GFx_HEADS = (
    ("PluginUiCreate", "554889e54157415641554154534881ec78020000"),
    ("PluginUiGet", "554889e54157415641554154534881ec98000000"),
    ("PluginUiSet", "554889e54157415641554154534881ec68040000"),
    ("PluginUiInvoke", "554889e54157415641554154534881ec18010000"),
    ("PluginUiRelease", "554889e55350b88f0000002347184889fb8d48f883f9037328"),
)


def relative(opcode, start, target):
    return opcode + struct.pack("<i", target - (start + len(opcode) + 4))


def install(scene_code, scene_rva, export_rva, read_instructions, retarget):
    site = pe_sym("PluginUiAfterAttach")
    failure = pe_sym("PluginUiAttachFailureJump")
    heads = {name: (pe_sym(name), bytes.fromhex(raw)) for name, raw in GFx_HEADS}
    invoke, _ = heads["PluginUiInvoke"]
    replay = MOV_RESULT + TEST_FLAGS
    join = site + len(replay)
    stock_call = relative(b"\xe8", site - 5, invoke)
    failure_jump = relative(b"\xe9", failure, site + len(MOV_RESULT))
    anchors = (
        (site - 5, stock_call + replay + bytes.fromhex("0f94c0")),  # SETE uses the replayed flags
        (failure - 3, bytes.fromhex("4531ff") + failure_jump),  # XOR r15d,r15d; JMP into the replay
        *heads.values(),
    )
    for rva, expected in anchors:
        if read_instructions(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected plugin UI stock instructions at PE RVA {rva:#x}")

    entry = scene_rva + len(scene_code)
    code = bytearray(MOV_RESULT + bytes.fromhex("84c07400"))  # test al,al; je common_test
    skip = len(code) - 1
    code.extend(bytes.fromhex("504883ec08"))  # save RAX; align RSP back to 16 before CALL
    code.extend(relative(b"\x48\x8d\x3d", entry + len(code), 0))  # RDI=PE image base
    code.extend(bytes.fromhex("4c89e64889da"))  # RSI=parent R12, RDX=child RBX
    code.extend(relative(b"\xff\x15", entry + len(code), export_rva))
    code.extend(bytes.fromhex("4883c40858"))  # restore RSP and RAX
    code[skip] = len(code) - skip - 1
    common_test = entry + len(code)
    code.extend(TEST_FLAGS)  # last flags writer on all paths
    code.extend(relative(b"\xe9", entry + len(code), join))

    # The earlier stock failure has already set r15d=0. Skip both MOV and
    # notification on that edge. The original INVOKE and all its args stay put.
    retarget(site, replay.hex(), entry, b"\xe9")
    retarget(failure, failure_jump.hex(), common_test, b"\xe9")
    scene_code.extend(code)
