"""Verify the writable mip handoff through the first two stock instructions.

Pass a staged retail.exe or omit the path to attach the stock baseline in memory.
"""
import struct
import sys
from pathlib import Path

START = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(START))
from installers.symbols import pe_sym
from tests.frame.test_ps5_frame_graph_jobs import pe_reader


def check(read):
    site = pe_sym("CreateRetailSceneSecondWritableFloatTarget")
    resume = pe_sym("ArenaAttachSite356")
    # Argument setup, image LEA and indirect IAT call precede the refusal check.
    pc = site + 10 + 7
    assert read(pc, 2) == b"\xff\x15"
    pc += 6
    assert read(pc, 8) == bytes.fromhex("4883f8ff75020f0b")
    pc += 8
    for offset, name in ((0, "Backing"), (8, "Zero")):
        assert read(pc, 7) == b"\x48\x8b\x50" + bytes([offset]) + b"\x48\x89\x15"
        target = pc + 11 + struct.unpack("<i", read(pc + 7, 4))[0]
        assert target == pe_sym("g_retailSceneWritableFloatMip" + name)
        pc += 11

    # The helper returned a pointer to three words. Sending the pointer itself
    # to the stock store used to overwrite the previously published third word.
    assert read(pc, 5) == bytes.fromhex("488b4010e9")
    assert pc + 9 + struct.unpack("<i", read(pc + 5, 4))[0] == resume
    assert read(resume, 10) == bytes.fromhex("4c8db598feffff488905")
    target = resume + 14 + struct.unpack("<i", read(resume + 10, 4))[0]
    assert target == pe_sym("g_retailSceneWritableFloatMipOne")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        staged = Path(sys.argv[1]).read_bytes()
    else:
        from installers.abi.attach_ps5_arena import attach
        baseline = START.parents[1] / "target/ps5-boot-current/retail.exe"
        staged = attach(bytearray(baseline.read_bytes()))
    check(pe_reader(staged))
    print("Scene backing and both writable mips verified through stock publication")
