"""Give relocated stock calls their original ELF return word (r46-m1).

Installer thunks that decline a cut replay the stock instruction they replaced.
For a replaced ``call D`` they emit ``call D; jmp R`` inside ``.svtext``, so the
callee sees a return word in our thunk region instead of ``R``, the original
ELF return. Every return-word admitted primitive (``025D58D0`` grid roots,
``0386A690``/``0386BC10`` keyed targets, raw/structured views, ``01BCBCD0``, ...)
then misses its admission tables and replays stock for a caller it owns
(r45-witness: ``025D58D0`` returns 0x10073820/0x10073B6A/0x10073EB4 are the
relocated calls at ELF 025D3426/025D3458/025D3483).

This pass runs once, after every installer has appended its code and before the
``.svtext`` section is emitted. It finds each relocated call by three
conditions that only a replayed stock call meets:

* ``.svtext`` holds ``E8 rel32 -> D`` with ``D`` inside the ELF image text,
* immediately followed by ``E9 rel32 -> R`` with ``R`` inside the ELF image text,
* the stock image holds ``E8 rel32 -> D`` at ``R - 5``.

The ``call D`` is rewritten in place into ``jmp stub`` where the stub is the
existing ``_StockCall`` idiom (``push rax; lea rax,[R]; xchg [rsp],rax;
jmp D``): ``D`` sees exactly the stock return word ``R`` and returns straight to
the original continuation. The following ``jmp R`` stays in place (it may be a
branch target). Registers, flags and the stack depth match the replaced call;
the only observable change is the return word, which becomes the original one.

Relocated calls that are not followed by a jump back (the thunk keeps working
after the call) keep their thunk return word; they are reported in
``attach.relocated_calls_kept`` for audit.
"""

import struct

STUB_BYTES = 17


def _stub(stub_rva, return_rva, callee_rva):
    code = bytearray(b"\x50\x48\x8d\x05")
    code += struct.pack("<i", return_rva - (stub_rva + 8))
    code += b"\x48\x87\x04\x24\xe9"
    code += struct.pack("<i", callee_rva - (stub_rva + STUB_BYTES))
    assert len(code) == STUB_BYTES
    return code


def scan(scene_code, scene_code_rva, stock_read, text_start, text_end):
    """Return (restored, kept): restored = [(call_rva, callee_rva, return_rva)].

    ``stock_read(rva, size)`` reads the unpatched image (None outside it).
    """
    restored, kept = [], []
    code = bytes(scene_code)
    limit = len(code) - 5
    at = code.find(b"\xe8")
    while 0 <= at <= limit:
        call_rva = scene_code_rva + at
        callee = call_rva + 5 + struct.unpack_from("<i", code, at + 1)[0]
        if text_start <= callee < text_end:
            back = None
            if at + 10 <= len(code) and code[at + 5] == 0xE9:
                back = call_rva + 10 + struct.unpack_from("<i", code, at + 6)[0]
            original = stock_read(back - 5, 5) if back and text_start + 5 <= back < text_end else None
            if (back is not None and original and original[0] == 0xE8
                    and back + struct.unpack_from("<i", original, 1)[0] == callee):
                restored.append((call_rva, callee, back))
                at = code.find(b"\xe8", at + 10)
                continue
            kept.append((call_rva, callee))
        at = code.find(b"\xe8", at + 1)
    # Byte-scan candidates without a jump back are mostly immediates; keep only
    # the ones that call a callee some relocated stock call also reaches.
    callees = {callee for _, callee, _ in restored}
    kept = [(rva, callee) for rva, callee in kept if callee in callees]
    return restored, kept


def restore_original_return_words(scene_code, scene_code_rva, stock_read, text_start, text_end):
    """Rewrite every relocated stock call; append the stubs. Returns the scan result."""
    restored, kept = scan(scene_code, scene_code_rva, stock_read, text_start, text_end)
    # Matches never overlap: the scan resumes after each 10-byte E8+E9 match.
    stubs = {}
    tail = bytearray()
    base = scene_code_rva + len(scene_code)
    for call_rva, callee, back in restored:
        key = (callee, back)
        if key not in stubs:
            stubs[key] = base + len(tail)
            tail += _stub(stubs[key], back, callee)
    for call_rva, callee, back in restored:
        at = call_rva - scene_code_rva
        scene_code[at] = 0xE9
        struct.pack_into("<i", scene_code, at + 1, stubs[(callee, back)] - (call_rva + 5))
    scene_code.extend(tail)
    return restored, kept
