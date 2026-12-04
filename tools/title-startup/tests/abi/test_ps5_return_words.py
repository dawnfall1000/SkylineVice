"""Unit checks for the relocated-call return-word pass (r46-m1).

Synthetic scene code only (no PE, no execution):
* a replayed ``call D; jmp R`` whose stock bytes at R-5 call D is rewritten to
  ``jmp stub`` and the stub is ``push rax; lea rax,[R]; xchg [rsp],rax; jmp D``;
* a call followed by more thunk work, or a jump back whose stock site calls a
  different callee, is left alone;
* identical (D, R) pairs share one stub.

Usage: py -3.12 -m pytest tools/title-startup/tests/abi/test_ps5_return_words.py
"""

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from installers.abi.attach_ps5_return_words import STUB_BYTES, restore_original_return_words  # noqa: E402

TEXT = (0x10000, 0x9000000)
SCENE = 0xFF0D000
D = 0x025E58D0          # PE RVA of ELF 025D58D0
SITE = 0x025E3426       # PE RVA of ELF 025D3426
R = SITE + 5


def rel(opcode, at, target):
    return bytes([opcode]) + struct.pack("<i", target - (at + 5))


def stock(callee_at_site):
    def read(rva, size):
        if rva == SITE and size == 5:
            return rel(0xE8, SITE, callee_at_site)
        return bytes(size)
    return read


def scene(*chunks):
    code = bytearray(b"\x90" * 16)
    marks = []
    for chunk in chunks:
        marks.append(SCENE + len(code))
        code += chunk(SCENE + len(code))
    return code, marks


def replay(at):
    return rel(0xE8, at, D) + rel(0xE9, at + 5, R)


def test_replayed_call_gets_the_original_return_word():
    code, (call,) = scene(replay)
    restored, kept = restore_original_return_words(code, SCENE, stock(D), *TEXT)
    assert restored == [(call, D, R)] and kept == []
    at = call - SCENE
    assert code[at] == 0xE9
    stub = call + 5 + struct.unpack_from("<i", code, at + 1)[0]
    s = code[stub - SCENE:stub - SCENE + STUB_BYTES]
    assert s[:4] == b"\x50\x48\x8d\x05" and s[8:13] == b"\x48\x87\x04\x24\xe9"
    assert stub + 8 + struct.unpack_from("<i", s, 4)[0] == R
    assert stub + 17 + struct.unpack_from("<i", s, 13)[0] == D
    # The jump back stays in place (it may be a branch target).
    assert code[at + 5] == 0xE9


def test_other_shapes_are_left_alone():
    code, _ = scene(lambda at: rel(0xE8, at, D) + b"\x48\x89\x03" + rel(0xE9, at + 8, R))
    before = bytes(code)
    restored, _ = restore_original_return_words(code, SCENE, stock(D), *TEXT)
    assert restored == [] and bytes(code) == before
    code, _ = scene(replay)
    before = bytes(code)
    restored, _ = restore_original_return_words(code, SCENE, stock(D + 0x10), *TEXT)
    assert restored == [] and bytes(code) == before


def test_identical_pairs_share_a_stub():
    code, marks = scene(replay, replay)
    size = len(code)
    restored, _ = restore_original_return_words(code, SCENE, stock(D), *TEXT)
    assert [c for c, _, _ in restored] == marks
    assert len(code) == size + STUB_BYTES
