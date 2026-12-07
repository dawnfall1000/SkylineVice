"""Exercise row 181 Cut A vertex thunks on synthetic x64 frames; never boots.

Checks every byte window against the original ELF and the given PE, rejects
each damaged window, then runs the emitted thunks with the original ELF
continuations copied into a fake image: nine distinct generated selectors,
per-selector native failure injection, stock replay with the original return
word and stack argument, the authored 20-vertex split, the 0120E17A consumer
guard, native-aware retirement and the reset stores. Generated meshes carry
the engine's inline declaration (element 0x500, stride word 8), the authored
mesh element 0x300 (stride 12); both are passed as the eighth argument, and
every failed bridge guard reports a typed (cut, guard, value) refusal first.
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


import argparse
import ctypes as C
import mmap
import struct
from pathlib import Path

import installers.sched.attach_ps5_row181_vertices as cut
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

PE = cut._pe
ROOT = _SV_ROOT
SHELL_VTABLE = 0x0A3DB270
STACK_GUARD = 0x0A3E9FA8


def run(read_elf, read_pe):
    scene, iat = 0x10100000, 0x10110000
    harness, data = 0x10120000, 0x10130000
    code, imports, patches, windows = bytearray(), {}, {}, []

    def read(rva, size):
        blob = bytes(read_elf(rva, size))
        assert bytes(read_pe(rva, size)) == blob, f'baseline diverges at {rva:#x}'
        windows.append((rva, size))
        return blob

    def retarget(rva, raw, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = target, bytes.fromhex(raw)

    cut.install_row181_vertices(code, scene, lambda n: imports.setdefault(n, iat + 8 * len(imports)),
                                retarget, read)
    assert len(patches) == 14 and len(imports) == 5
    spans = sorted((rva, rva + len(raw)) for rva, (_, raw) in patches.items())
    assert all(end <= following for (_, end), (following, _) in zip(spans, spans[1:]))
    checked = sorted(set(windows))
    for rva, _ in checked:
        writes = []

        def damaged(addr, size, rva=rva):
            good = bytes(read_elf(addr, size))
            return bytes((good[0] ^ 1,)) + good[1:] if addr == rva else good
        try:
            cut.install_row181_vertices(bytearray(), scene, imports.__getitem__,
                                        lambda *a: writes.append(a), damaged)
        except ValueError:
            assert not writes
        else:
            raise AssertionError(f'accepted damaged window at {rva:#x}')
    print(f'{len(checked)} ELF/PE byte windows checked and each damaged window rejected')

    kernel = C.WinDLL('kernel32', use_last_error=True)
    va, vf = kernel.VirtualAlloc, kernel.VirtualFree
    va.argtypes, va.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    vf.argtypes, vf.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = va(None, data + 0x10000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, blob):
        blob = bytes.fromhex(blob) if isinstance(blob, str) else bytes(blob)
        for page in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if not va(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, blob, len(blob))

    def value(rva, val, fmt='<Q'):
        put(rva, struct.pack(fmt, val))

    def fetch(rva, fmt='<Q'):
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))[0]

    def copy(start, end):
        put(PE(start), bytes(read_elf(PE(start), end - start)))

    # Data layout (RVA offsets inside the data page block).
    SAVED, CAP_EPI, CAP_PREP, CAP_STAT, CAP_RESET = (data + o for o in (0x0, 0x20, 0x60, 0xb0, 0xe0))
    CAP_STOCK, CAP_DTOR, CAP_RETIRE, CAP_REFUSE = data + 0x100, data + 0x160, data + 0x200, data + 0x380
    PREP_RET, RETIRE_RET, STAT_RET, RESET_RET, STOCK_RET = (data + o for o in (0x400, 0x440, 0x480, 0x484, 0x488))
    FRAMES, BUILDER = data + 0x1000, data + 0x2000
    SHELLS, SOURCE = data + 0x3000, data + 0x4000
    EPI, TRAP_EPI = harness + 0x800, harness + 0x880

    def stub(rva, body):
        put(rva, body.code if isinstance(body, _Thunk) else body)

    # prepare(image, ordinal, shell, source, count, stride, [rsp+8] byte_len, [rsp+0x10] element)
    t = _Thunk(harness + 0x1000)
    t.rel('4c8d15', CAP_PREP)
    t.raw('49893a498972084989521049894a184d8942204d894a28')
    t.raw('488b44240849894230' '4889e083e00f49894238' '49ff4240' '488b44241049894248')
    t.rel('488d05', PREP_RET)
    t.raw('8b04b0c3')
    stub(t.base, t)
    t = _Thunk(harness + 0x1100)      # status(image, record, shell)
    t.rel('4c8d15', CAP_STAT)
    t.raw('49893a498972084989521049ff4218')
    t.rel('8b05', STAT_RET)
    t.raw('c3')
    stub(t.base, t)
    t = _Thunk(harness + 0x1200)      # retire(image, ordinal, slot): per-ordinal records
    t.rel('4c8d15', CAP_RETIRE)
    t.raw('4889f0c1e0054c01d0' '488938' '48895008' '48ff4010')
    t.rel('488d05', RETIRE_RET)
    t.raw('8b04b0c3')
    stub(t.base, t)
    t = _Thunk(harness + 0x1300)      # reset(image)
    t.rel('4c8d15', CAP_RESET)
    t.raw('49893a49ff4208')
    t.rel('8b05', RESET_RET)
    t.raw('c3')
    stub(t.base, t)
    for rva, ret in ((PE(0x02C1F370), 'stock_al'), (PE(0x02C16D50), 'stock_rax')):
        t = _Thunk(rva)                # Stock callee: all args, return word, stack arg.
        t.rel('4c8d15', CAP_STOCK)
        t.raw('49893a498972084989521049894a184d8942204d894a28')
        t.raw('488b042449894230488b44240849894238' '49ff4240')
        t.rel('488b05', STOCK_RET)
        t.raw('c3')
        stub(rva, t)
    t = _Thunk(harness + 0x1500)      # refuse(image, cut, guard, value)
    t.rel('4c8d15', CAP_REFUSE)
    t.raw('49893a' '49897208' '49895210' '49894a18' '49ff4220' 'c3')
    stub(t.base, t)
    t = _Thunk(harness + 0x1400)      # Shell destructor (vtable +8).
    t.rel('4c8d15', CAP_DTOR)
    t.raw('49893a49ff4208c3')
    stub(t.base, t)
    for name, target in (('prepare', 0x1000), ('status', 0x1100), ('retire', 0x1200), ('reset', 0x1300),
                         ('refuse', 0x1500)):
        value(imports[cut._SYMBOLS[name]], base + harness + target)
    value(PE(SHELL_VTABLE), 0)
    value(PE(SHELL_VTABLE) + 8, base + harness + 0x1400)
    value(PE(STACK_GUARD), base + data + 0x500)

    # Original continuations, then a synthetic join to the harness epilogue.
    copy(0x02C19A32, 0x02C19A55)
    copy(0x02C169AC, 0x02C169B3)
    for start in (0x02C19A55, 0x02C169B3, 0x0120E182, 0x0699EE8B, 0x062EEF9E):
        j = _Thunk(PE(start))
        j.rel('e9', EPI)
        put(PE(start), j.code)
    for site, _, ordinal in cut.retire_sites():
        copy(site + 7, site + cut.RETIRE_STEP)
    copy(0x062EEEF3, 0x062EEF9E)
    put(scene, code)
    for rva, (target, raw) in patches.items():
        put(rva, b'\xe9' + struct.pack('<i', target - rva - 5) + b'\x90' * (len(raw) - 5))

    e = _Thunk(EPI)
    for op, off in (('488905', 0), ('48890d', 8), ('488915', 0x10), ('4c8935', 0x18)):
        e.rel(op, CAP_EPI + off)
    e.raw('b80d600000')
    e.rel('488b25', SAVED)
    e.raw('4883c408415f415e415d415c5e5f5d5bc3')
    put(EPI, e.code)
    e = _Thunk(TRAP_EPI)
    e.raw('b8adde0000')
    e.rel('488b25', SAVED)
    e.raw('4883c408415f415e415d415c5e5f5d5bc3')
    put(TRAP_EPI, e.code)

    def execute(target, regs, pre=''):
        h = _Thunk(harness)
        h.raw('53555756415441554156415748' '83ec08')
        h.rel('488925', SAVED)
        enc = {'rax': '48b8', 'rbx': '48bb', 'rcx': '48b9', 'rdx': '48ba', 'rsi': '48be', 'rdi': '48bf',
               'rbp': '48bd', 'r8': '49b8', 'r9': '49b9', 'r13': '49bd', 'r14': '49be', 'r15': '49bf'}
        for reg, val in regs.items():
            h.raw(enc[reg])
            h.code.extend(struct.pack('<Q', val & (1 << 64) - 1))
        h.raw('c5f857c0')            # xmm0 = 0 for the reset stores
        h.raw(pre)
        h.rel('e9', target)
        put(harness, h.code)
        return C.CFUNCTYPE(C.c_uint64)(base + harness)()

    caught = []
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    lo, hi = base + scene, base + scene + len(code)

    @trap_ty
    def handler(p):
        record, context = p[:2]
        pc = C.c_uint64.from_address(context + 0xf8)
        if C.c_uint32.from_address(record).value != 0xc000001d or not lo <= pc.value < hi:
            return 0
        caught.append(pc.value - base)
        pc.value = base + TRAP_EPI
        return -1

    def thunk_of(rva):
        starts = sorted(target for target, _ in patches.values())
        return max(s for s in starts if s <= rva)

    def trapped(site_elf, result):
        assert result == 0xdead, hex(result)
        assert thunk_of(caught[-1]) == patches[PE(site_elf)][0]

    add, remove = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add.argtypes, add.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove.argtypes = (C.c_void_p,)
    token = add(1, handler)
    assert token
    try:
        image = base
        # ---------------- Generated meshes (02C19A2D).
        def frames(ret, parent=cut.PARENT_RETURN, row=cut.ROW_RETURN):
            d, p, r = FRAMES, FRAMES + 0x40, FRAMES + 0x80
            value(d, base + p)
            value(d + 8, base + PE(ret))
            value(p, base + r)
            value(p + 8, base + PE(parent))
            value(r, 0)
            value(r + 8, base + PE(row))
            return base + d

        def generated(ordinal, *, ret=None, rec=None, mode=0, flags=1, stack=0, stride=8,
                      parent=cut.PARENT_RETURN, r8_delta=0, prep=1, stock_al=1, elements=1):
            count = cut.vertex_count(ordinal)
            record = PE(cut.record(ordinal))
            value(record, count, '<I')
            value(record + 8, 0)
            shell = SHELLS + 0x40 * ordinal
            put(shell, struct.pack('<Q', base + PE(SHELL_VTABLE)) + bytes(0x38))
            put(SOURCE, bytes(range(256)) * 4)
            value(BUILDER + 0x30, base + PE(cut.record(ordinal) if rec is None else rec))
            put(BUILDER + 0x1f0, struct.pack('<4Q', base + SOURCE, count * 8, 0, 0))
            value(BUILDER + 0x4f8, 0x500, '<I')     # 02C18D7F inline declaration element
            value(BUILDER + 0x578, elements, '<H')  # 02C18D86 element count word
            value(PREP_RET + 4 * ordinal, prep, '<I')
            value(STOCK_RET, stock_al)
            for capture in (CAP_PREP, CAP_STOCK, CAP_DTOR, CAP_REFUSE):
                put(capture, bytes(0x50))
            result = execute(PE(0x02C19A2D), {
                'rbp': frames(cut.GENERATED[ordinal][0] if ret is None else ret, parent),
                'rbx': base + BUILDER, 'r14': base + shell, 'rdi': base + shell,
                'rsi': count, 'rdx': stride, 'rcx': mode, 'r8': base + BUILDER + 0x1f0 + r8_delta,
                'r9': flags, 'r15': 0x1515}, pre='4883ec086a' + f'{stack:02x}')
            return result, record, shell, count

        for ordinal, (ret, _) in enumerate(cut.GENERATED):
            result, record, shell, count = generated(ordinal)
            assert result == 0x600d
            prep = struct.unpack('<10Q', C.string_at(base + CAP_PREP, 80))
            assert prep[:9] == (image, ordinal, base + shell, base + SOURCE, count, 8, count * 8, 8, 1), (ordinal, prep)
            assert prep[9] & 0xffffffff == 0x500, (ordinal, prep)
            assert fetch(record + 8) == base + shell and fetch(CAP_DTOR + 8) == 0
            assert fetch(CAP_EPI + 0x18) == base + shell
            assert fetch(CAP_STOCK + 0x40) == 0
        counts = [cut.vertex_count(o) for o in range(10)]
        assert counts == [288, 1200, 4000, 192, 328, 2016, 192, 520, 776, 20]
        print('nine distinct generated selectors: ordinal, record, count, declaration stride 8, 7th/8th stack args, '
              'aligned call and real-shell +8 store checked')

        for failing in range(9):
            for ordinal in range(9):
                result, record, shell, _ = generated(ordinal, prep=2 if ordinal == failing else 1)
                assert result == 0x600d
                if ordinal == failing:
                    assert fetch(record + 8) == 0 and fetch(CAP_EPI + 0x18) == 0
                    assert fetch(CAP_DTOR + 8) == 1 and fetch(CAP_DTOR) == base + shell
                else:
                    assert fetch(record + 8) == base + shell and fetch(CAP_DTOR + 8) == 0
        print('per-selector native allocation failure: AL=0, real destructor once, null +8 store, others published')

        result, record, shell, count = generated(0, prep=0)
        stock = struct.unpack('<9Q', C.string_at(base + CAP_STOCK, 72))
        assert result == 0x600d and fetch(CAP_PREP + 0x40) == 1
        assert stock == (base + shell, count, 8, 0, base + BUILDER + 0x1f0, 1,
                         base + PE(0x02C19A32), 0, 1)
        assert fetch(record + 8) == base + shell
        result, record, shell, _ = generated(0, prep=0, stock_al=0)
        assert fetch(record + 8) == 0 and fetch(CAP_DTOR + 8) == 1
        result, record, shell, _ = generated(0, ret=0x03C5FAAD)
        assert result == 0x600d and fetch(CAP_PREP + 0x40) == 0 and fetch(CAP_STOCK + 0x40) == 1
        assert fetch(CAP_STOCK + 0x30) == base + PE(0x02C19A32) and fetch(CAP_STOCK + 0x38) == 0
        print('stock replay: host stock answer and unrelated builder caller keep original return word/stack slot')

        for kwargs, guard in (({'rec': cut.record(1)}, cut.G_RECORD), ({'mode': 1}, cut.G_MODE),
                              ({'flags': 0}, cut.G_FLAGS), ({'stack': 1}, cut.G_STACK),
                              ({'elements': 2}, cut.G_ELEMENTS), ({'parent': 0x02F34C0C}, cut.G_PARENT),
                              ({'r8_delta': 8}, cut.G_DESCRIPTOR), ({'prep': 3}, cut.G_HOST)):
            result = generated(2, **kwargs)[0]
            trapped(0x02C19A2D, result)
            assert fetch(CAP_STOCK + 0x40) == 0
            refusal = struct.unpack('<5Q', C.string_at(base + CAP_REFUSE, 40))
            assert refusal[:3] == (image, cut.CUT_GENERATED, guard) and refusal[4] == 1, (kwargs, refusal)
        # The stride is the declaration's word, not a bridge guard: a 12 reaches the host.
        assert generated(2, stride=12, prep=0)[0] == 0x600d and fetch(CAP_PREP + 0x28) == 12
        print('generated rejects: typed record, mode, flags, stack word, element count, ancestry, descriptor, host refusal')

        # ---------------- Authored 20-vertex mesh (02C169A7).
        authored_payload = bytes(range(240))

        def authored(*, prep=1, ret=cut.AUTHORED_RETURN, edi=20, esi=12, slot=0, length=240, stock_rax=0x1234,
                     elements=1):
            value(PE(cut.AUTHORED_SLOT), slot)
            put(SOURCE, authored_payload)
            put(BUILDER + 0x18, struct.pack('<4Q', base + SOURCE, length, 0, 0))
            value(BUILDER + 0x40, 0x300, '<I')      # 02C168B9 declaration element
            value(BUILDER + 0xc0, elements, '<H')   # its element count word
            value(PREP_RET + 4 * 9, prep, '<I')
            value(STOCK_RET, stock_rax)
            for capture in (CAP_PREP, CAP_STOCK, CAP_REFUSE):
                put(capture, bytes(0x50))
            d, r = FRAMES, FRAMES + 0x80
            value(d, base + r)
            value(d + 8, base + PE(ret))
            value(r + 8, base + PE(cut.ROW_RETURN))
            return execute(PE(0x02C169A7), {
                'rbp': base + d, 'rbx': base + BUILDER, 'rcx': base + BUILDER + 0x18,
                'rdi': edi, 'rsi': esi, 'rdx': 0, 'r8': 1, 'r9': 0})

        for prep in (1, 2):
            assert authored(prep=prep) == 0x600d and fetch(CAP_EPI) == 0
            prep_args = struct.unpack('<10Q', C.string_at(base + CAP_PREP, 80))
            assert prep_args[:9] == (image, 9, 0, base + SOURCE, 20, 12, 240, 8, 1), prep_args
            assert prep_args[9] & 0xffffffff == 0x300, prep_args
            assert fetch(PE(cut.AUTHORED_SLOT)) == 0 and fetch(CAP_STOCK + 0x40) == 0
        assert authored(prep=0) == 0x600d
        stock = struct.unpack('<9Q', C.string_at(base + CAP_STOCK, 72))
        # No stack argument at this call; slot +8 is the caller's own frame.
        assert stock[:7] + stock[8:] == (20, 12, 0, base + BUILDER + 0x18, 1, 0, base + PE(0x02C169AC), 1), stock
        assert fetch(PE(cut.AUTHORED_SLOT)) == 0x1234 and fetch(CAP_EPI) == 0x1234
        assert authored(ret=0x02F34C07) == 0x600d and fetch(CAP_PREP + 0x40) == 0
        assert authored(slot=0x77) == 0x600d and fetch(CAP_PREP + 0x40) == 0 and fetch(CAP_STOCK + 0x40) == 1
        for kwargs, guard in (({'edi': 21}, cut.G_COUNT), ({'elements': 0}, cut.G_ELEMENTS),
                              ({'prep': 3}, cut.G_HOST)):
            trapped(0x02C169A7, authored(**kwargs))
            refusal = struct.unpack('<5Q', C.string_at(base + CAP_REFUSE, 40))
            assert refusal[:3] == (image, cut.CUT_AUTHORED, guard) and refusal[4] == 1, (kwargs, refusal)
        # Stride and length belong to the declaration and are checked by the host.
        assert authored(esi=16, length=320, prep=0) == 0x600d and fetch(CAP_PREP + 0x28) == 16
        print('authored 20-vertex: native/failure RAX=0 store, stock replay, unrelated return, published slot, rejects')

        # ---------------- First consumer guard (0120E17A).
        def consumer(record_rva, status=0):
            shell = SHELLS + 0x800
            put(shell, bytes(12) + struct.pack('<H', 0xa00c) + bytes(2))
            value(record_rva + 8, base + shell)
            value(STAT_RET, status, '<I')
            put(CAP_STAT, bytes(0x20))
            return execute(PE(0x0120E17A), {'r14': base + record_rva, 'rcx': 0x55, 'rdx': 0x66}), shell

        result, shell = consumer(data + 0x5000)
        assert result == 0x600d and fetch(CAP_STAT + 0x18) == 0
        assert fetch(CAP_EPI + 8) == base + shell and fetch(CAP_EPI + 0x10) == 0xa00c
        for ordinal in range(10):
            record = PE(cut.record(ordinal))
            result, shell = consumer(record)
            assert result == 0x600d and fetch(CAP_EPI + 0x10) == 0xa00c
            assert struct.unpack('<4Q', C.string_at(base + CAP_STAT, 32)) == (image, base + record, base + shell, 1)
            trapped(0x0120E17A, consumer(record, status=1)[0])
        result, _ = consumer(PE(cut.record(10)))
        assert result == 0x600d and fetch(CAP_STAT + 0x18) == 0
        print('consumer 0120E17A: off-table fast path, ten in-table status calls, native refusal before old +8 deref')

        # ---------------- Retirement chain (0699ED69..0699EE8B).
        def retire(results, slots):
            put(CAP_RETIRE, bytes(0x20 * 10))
            put(CAP_DTOR, bytes(0x10))
            for ordinal in range(10):
                value(RETIRE_RET + 4 * ordinal, results[ordinal], '<I')
                slot = slots[ordinal]
                if slot:
                    put(SHELLS + 0x40 * ordinal, struct.pack('<Q', base + PE(SHELL_VTABLE)) + bytes(0x38))
                value(PE(cut.record(ordinal)) + 8, base + SHELLS + 0x40 * ordinal if slot else 0)
            return execute(PE(cut.RETIRE_FIRST), {})

        slots = [1, 0] * 4 + [1, 0]
        assert retire([1, 0, 1, 1, 0, 0, 1, 0, 0, 1], slots) == 0x600d
        for ordinal in range(10):
            entry = struct.unpack('<3Q', C.string_at(base + CAP_RETIRE + 0x20 * ordinal, 24))
            expected_slot = base + SHELLS + 0x40 * ordinal if slots[ordinal] else 0
            assert entry == (image, expected_slot, 1), (ordinal, entry)
            assert fetch(PE(cut.record(ordinal)) + 8) == 0
        assert fetch(CAP_DTOR + 8) == sum(slots)
        for failing in range(10):
            results = [1] * 10
            results[failing] = 3
            trapped(cut.RETIRE_FIRST + cut.RETIRE_STEP * failing, retire(results, [1] * 10))
            assert fetch(CAP_DTOR + 8) == failing
        print('retirement: all ten loads classify first, keep stock destructor/clear, each refusal stops before its owner')

        # ---------------- Reset stores (062EEEEC..062EEF96).
        for other in (0x0BE45C58, 0x0B3EFC88, 0x0D6FFC58, 0x0B4237E8):
            value(PE(other), 0x3333)
        for ordinal in range(10):
            value(PE(cut.record(ordinal)), 99, '<I')
            value(PE(cut.record(ordinal)) + 8, 0x1111)
            value(PE(cut.record(ordinal)) + 0x10, 0x2222)
        for status in (0, 1):
            value(RESET_RET, status, '<I')
            put(CAP_RESET, bytes(0x10))
            assert execute(PE(cut.RESET[0]), {'r15': 0, 'r13': 0x7f}) == 0x600d
            assert fetch(CAP_RESET) == image and fetch(CAP_RESET + 8) == 1
            for ordinal in range(10):
                assert fetch(PE(cut.record(ordinal)), '<I') == 0
                assert fetch(PE(cut.record(ordinal)) + 8) == 0 and fetch(PE(cut.record(ordinal)) + 0x10) == 0
        value(RESET_RET, 3, '<I')
        trapped(cut.RESET[0], execute(PE(cut.RESET[0]), {'r15': 0, 'r13': 0x7f}))
        print('reset: host notified before the original count/shell/layout clears; refusal traps')
    finally:
        remove(token)
        assert vf(base, 0, 0x8000)
    print('row 181 vertex thunks passed')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?', default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('baseline', type=Path, nargs='?', default=ROOT / 'target/ps5-boot-current/retail.exe')
    args = parser.parse_args()
    with args.elf.open('rb') as a, args.baseline.open('rb') as b:
        with mmap.mmap(a.fileno(), 0, access=mmap.ACCESS_READ) as elf, \
                mmap.mmap(b.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            run(*readers(elf, pe))


if __name__ == '__main__':
    main()
