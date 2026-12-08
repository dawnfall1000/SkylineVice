"""Static fixture for the r78 Scaleform HAL draw / BeginFrame installers on real retail bytes.

1. Every window and anchor of attach_ps5_sf_hal_draw against the ELF.
2. Each window's resume target is the byte-checked continuation, the cut
   windows are disjoint from every other UI installer window, and from each
   other.
3. The installer builds every thunk; a damaged byte in any window is refused.
4. The narrowed ring (attach_ps5_ui_context RING_FRONTIERS / RING_VCALLS)
   matches the ELF and the admitted vcall targets are the mapped complex-mesh
   item methods (vtable slots resolved from the ELF RELA table).
5. The scheduler arm 0524F80F is no longer a UD2 site in the arena installer.
6. The BeginDisplay default-target cut 0050E3BE runs (x64, real ELF bytes of
   0050E3CE..0050E3EA) for a live context, the records route, the stock skip
   and the refusal.

Usage: py -3.12 test_ps5_sf_hal_draw.py [--elf PATH]
Needs SKYLINEVICE_RUNTIME_SYMBOLS (svsym with the r78 names).
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import struct
from pathlib import Path

import installers.ui.attach_ps5_sf_hal_draw as mod
import installers.ui.attach_ps5_ui_context as ui
import installers.ui.attach_ps5_sf_publish as pub
import installers.ui.attach_ps5_sf_material as mat
import installers.ui.attach_ps5_sf_hal_init as init
from installers.symbols import sym


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 32)
        entsize, count = struct.unpack_from('<HH', self.data, 54)
        self.loads = [struct.unpack_from('<IIQQQQ', self.data, phoff + entsize * i) for i in range(count)]

    def read(self, va, size):
        for kind, _, offset, start, _, filesz in self.loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return self.data[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')


def preflight(elf):
    for va, raw in mod.windows():
        assert elf.read(va, len(raw) // 2).hex() == raw, f'ELF differs at {va:#x}'
    # Resume targets: the windows end exactly where the mapped console work starts.
    assert mod.CONST_SITE[0] + 28 == 0x01A20D8B
    assert mod.CONST_SITE[2] == 0x01A20E2E and mod.DECL_SITE[2] == mod.DECL_SITE[0] + 0x18
    # 01A210AC jz target is the colour store's successor 01A210FC.
    jz = mod.BLEND_LOAD[0] + 11
    assert jz + 2 + elf.read(jz + 1, 1)[0] == mod.COLOUR_SITE[2]
    # 01A21276 is the RendererDrawIndexed call the submit cut replaces.
    assert elf.read(sym('SubmitRetailUiIndexedBatch'), 5) == bytes.fromhex('e8b5cc66fe')
    # One owner: the submit taps are no longer installed by sf_publish / listed by ui_batches.
    assert not {va for _, va, *_ in mod.PUBLISH_TAPS} & {va for va, *_ in pub.SITES}
    assert mod.SUBMIT_SITE[2] == sym('SubmitRetailUiIndexedBatch') + 0x1A
    owned = [(va, raw) for va, raw, _ in mod.SITES] + [(va, raw) for _, va, raw, _ in mod.PUBLISH_TAPS]
    others = list(pub.WINDOWS) + [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.RING_FRONTIERS, *ui.RING_VCALLS)]
    others += [(va, raw) for va, raw in init.windows()]
    others += [(va, raw) for va, raw, *_ in getattr(mat, 'SITES', ())]
    spans = sorted((va, va + len(raw) // 2, i < len(owned)) for i, (va, raw) in enumerate(owned + others))
    for (a, end, mine), (b, _, mine2) in zip(spans, spans[1:]):
        assert end <= b or not (mine or mine2), f'overlap {a:#x}..{end:#x} / {b:#x}'
    return len(mod.windows())


def install(read):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        assert read(rva, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[rva] = target

    n = mod.install_sf_hal_draw(code, 0x10100000,
                                lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)),
                                patch, read)
    return n, code, imports, patches


def damaged(elf):
    for va, raw in mod.windows():
        def read(rva, count, va=va):
            data = bytearray(elf.read(rva - 0x10000, count))
            if rva <= va + 0x10000 < rva + count:
                data[va + 0x10000 - rva] ^= 0xFF
            return bytes(data)
        try:
            install(read)
        except ValueError:
            continue
        raise AssertionError(f'damaged window {va:#x} accepted')
    return len(mod.windows())


def ring(elf):
    for va, sig, *_ in (*ui.RING_FRONTIERS, *ui.RING_VCALLS):
        assert elf.read(va, len(sig) // 2).hex() == sig, f'ring window {va:#x}'
    served = {sym('DispatchRetailUiPreparedPrimitiveDraw'), sym('UiContextRingFrontiersAnchor40'),
              sym('UiContextRingFrontiersAnchor42'), sym('UiContextRingFrontiersAnchor44'),
              sym('UiContextRingFrontiersAnchor47')}
    assert not served & {row[0] for row in ui.RING_FRONTIERS}
    # Emit methods tail-jump (01A1FDDF / 08F0A4xx) to DrawRetailScaleformComplexMeshRuns 01A1FDF0.
    for target in (sym('SfHalComplexEmitDispatch'), sym('SfHalComplexEmitDispatchAlt')):
        code = elf.read(target, 0x60)
        hits = [i for i in range(len(code) - 4) if code[i] == 0xE9
                and target + i + 5 + struct.unpack_from('<i', code, i + 1)[0] == 0x01A1FDF0]
        assert hits and code[:4] == bytes.fromhex('837a3000'), hex(target)
    # Prepare methods share the [item+2C] guard of the complex-mesh prepare.
    for target in (sym('SfHalAlternatePrepare'), sym('SfHalAlternatePrepareAlt')):
        assert elf.read(target, 4) == bytes.fromhex('837a2c00'), hex(target)
    for row in ui.RING_VCALLS:
        t = ui.build_ring_vcall(0x0F00_0000, row, log_iat=0x0E00_0000)
        assert bytes(t.finish()).endswith(b'\x0f\x0b')
    return len(ui.RING_FRONTIERS) + len(ui.RING_VCALLS)


def arena_arm():
    text = (Path(_SV_START) / 'installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    assert '(pe_sym("SelectActiveSchedulerCleanupRoots"), bytes.fromhex(' not in text
    assert 'SF_HAL_DRAW_EXPORTS' in text and 'install_sf_hal_draw(' in text
    return 1


def default_target_thunk(elf):
    """Execute the 0050E3BE cut: thunk + the real stock bytes it resumes into."""
    import ctypes as C
    k = C.WinDLL('kernel32')
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    size = 0x00700000
    base = k.VirtualAlloc(None, size, 0x3000, 0x40)
    assert base
    shift = 0x10000
    site, raw, build = mod.DEFAULT_TARGET_SITE
    check, skip = sym('SfHalDefaultTargetStackCheck'), sym('SfHalDefaultTargetSkip')
    thunk, iat, spy, harness, data = 0x00600000, 0x00610000, 0x00611000, 0x00612000, 0x00620000
    hal, ctx, frame = data + 0x10000, data + 0x30000, data + 0x50000
    names = ('rsp', 'status', 'exit', 'rsi', 'rdx', 'rax', 'a0', 'a1', 'a2', 'a3', 'calls', 'out_c', 'out_d')
    f = {n: data + 8 * i for i, n in enumerate(names)}

    def put(rva, b):
        b = bytes.fromhex(b) if isinstance(b, str) else bytes(b)
        C.memmove(base + rva, b, len(b))

    def word(rva, value=None):
        cell = C.c_uint64.from_address(base + rva)
        if value is not None:
            cell.value = value
        return cell.value

    def rip(start, op, dest):
        a = bytes.fromhex(op)
        return a + struct.pack('<i', dest - start - len(a) - 4)

    def script(start, pairs):
        buf = bytearray()
        for op, dest in pairs:
            buf += bytes.fromhex(op) if dest is None else rip(start + len(buf), op, dest)
        put(start, buf)

    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    exit_stubs = {}

    @handler_type
    def handler(p):
        ip = C.c_uint64.from_address(p[1] + 0xF8)
        if (C.c_uint32.from_address(p[0]).value != 0xC000001D
                or not base + thunk <= ip.value < base + thunk + 0x1000
                or C.string_at(ip.value, 2) != b'\x0f\x0b'):
            return 0
        traps.append(ip.value)
        ip.value = base + exit_stubs['trap']
        return -1

    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_type]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    veh = k.AddVectoredExceptionHandler(1, handler)
    try:
        # The patched site and the real stock bytes 0050E3CE..0050E3EA after it.
        t = mod.build_default_target(thunk, iat)
        put(thunk, t.finish())
        put(site + shift, rip(site + shift, 'e9', thunk))
        put(check + shift, elf.read(check, sym('SfHalDefaultTargetBuild') - check))
        # Exit stubs record (id, rsi, rdx, rax) and return to the harness.
        for i, (key, at) in enumerate((('build', sym('SfHalDefaultTargetBuild') + shift),
                                       ('skip', skip + shift), ('trap', 0x00613000))):
            exit_stubs[key] = at
            script(at, [('488935', f['rsi']), ('488915', f['rdx']), ('488905', f['rax']),
                        ('48c705', f['exit'] - 4), (struct.pack('<I', i + 1).hex(), None),  # imm32 follows disp
                        ('488b25', f['rsp']), ('415f415e415d415c5f5e5d5bc3', None)])
        # Native owner spy: (image, hal, rbp, out) -> status; out <- (out_c, out_d).
        word(iat, base + spy)
        script(spy, [('48893d', f['a0']), ('488935', f['a1']), ('488915', f['a2']), ('48890d', f['a3']),
                     ('ff05', f['calls']), ('488b05', f['out_c']), ('488901', None),
                     ('488b05', f['out_d']), ('48894108', None), ('8b05', f['status']), ('c3', None)])
        code = bytearray.fromhex('535556574154415541564157')  # push rbx,rbp,rsi,rdi,r12-r15
        start = harness

        def emit(op, dest=None):
            code.extend(bytes.fromhex(op) if dest is None else rip(start + len(code), op, dest))
        emit('488925', f['rsp'])
        emit('48bb' + struct.pack('<Q', base + hal).hex())
        emit('48bd' + struct.pack('<Q', base + frame).hex())
        emit('48be' + struct.pack('<Q', 0x5151).hex())
        emit('48ba' + struct.pack('<Q', 0xD0D0).hex())
        emit('48b8' + struct.pack('<Q', 0xAAAA).hex())
        emit('e9', site + shift)
        put(harness, code)
        run = C.CFUNCTYPE(None)(base + harness)

        def invoke(status, context):
            for n in ('exit', 'rsi', 'rdx', 'rax', 'calls'):
                word(f[n], 0)
            word(f['status'], status)
            word(hal + 0x9BA0, base + ctx if context else 0)
            n = len(traps)
            run()
            return word(f['exit']), len(traps) - n

        word(f['out_c'], 0xC010)
        word(f['out_d'], 0xDE20)
        word(ctx + 0x124D0, 0xC0C0)
        word(ctx + 0x12510, 0xD0D0D0)
        # Live context: no native call, stock loads from [ctx+124D0]/[ctx+12510].
        word(hal + 0x1B0, 0)
        assert invoke(1, True) == (1, 0) and word(f['calls']) == 0
        assert (word(f['rsi']), word(f['rdx']), word(f['rax'])) == (0xC0C0, 0xD0D0D0, base + ctx)
        word(hal + 0x1B0, 1)
        assert invoke(1, True) == (2, 0) and word(f['calls']) == 0   # non-empty stack: stock skip
        # Null context, records: RSI/RDX = native records, args (image, hal, rbp, out).
        assert invoke(1, False) == (1, 0) and word(f['calls']) == 1
        assert (word(f['rsi']), word(f['rdx'])) == (0xC010, 0xDE20)
        assert [word(f[a]) for a in ('a0', 'a1', 'a2')] == [base, base + hal, base + frame]
        # Status 0: stock skip; the native owner leaves `out` (the saved RSI/RDX) untouched.
        word(f['out_c'], 0x5151)
        word(f['out_d'], 0xD0D0)
        assert invoke(0, False) == (2, 0) and (word(f['rsi']), word(f['rdx'])) == (0x5151, 0xD0D0)
        assert invoke(2, False) == (3, 1)
        return 5
    finally:
        k.RemoveVectoredExceptionHandler(veh)
        k.VirtualFree(C.c_void_p(base), 0, 0x8000)


def viewport_draw_thunk(elf):
    """r87: execute the 005128DD viewport batch draw frontier. The 00513490 caller
    (return 00513495, ELF literal) inside the ordered parent (frame returning to
    018E4B82) reaches the stock 01A1FFA0 call with a null context and a nonzero
    [HAL+258] (the live HAL's MatrixState); the end flush caller keeps its native
    route; a foreign caller replays stock."""
    import ctypes as C
    k = C.WinDLL('kernel32')
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    base = k.VirtualAlloc(None, 0x02000000, 0x3000, 0x40)
    assert base
    shift = 0x10000
    site, raw, callee, _ = ui.VIEWPORT_DRAW
    assert elf.read(site, 5).hex() == raw
    assert ui.sym('UiContextBuildViewportDrawFrontierSite120') == 0x00513495
    assert site + 5 == 0x005128E2 and callee == 0x01A1FFA0
    thunk, iat, spy, harness, data = 0x01F00000, 0x01F10000, 0x01F11000, 0x01F12000, 0x01F20000
    hal, frames = data + 0x10000, data + 0x30000
    f = {n: data + 8 * i for i, n in enumerate(('rsp', 'exit', 'calls'))}

    def put(rva, b):
        b = bytes.fromhex(b) if isinstance(b, str) else bytes(b)
        C.memmove(base + rva, b, len(b))

    def word(rva, value=None):
        cell = C.c_uint64.from_address(base + rva)
        if value is not None:
            cell.value = value
        return cell.value

    def rip(start, op, dest):
        a = bytes.fromhex(op)
        return a + struct.pack('<i', dest - start - len(a) - 4)

    def script(start, pairs):
        buf = bytearray()
        for op, dest in pairs:
            buf += bytes.fromhex(op) if dest is None else rip(start + len(buf), op, dest)
        put(start, buf)

    traps = []
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    trap_exit = 0x01F13000

    @handler_type
    def handler(p):
        ip = C.c_uint64.from_address(p[1] + 0xF8)
        if (C.c_uint32.from_address(p[0]).value != 0xC000001D
                or not base + thunk <= ip.value < base + thunk + 0x1000
                or C.string_at(ip.value, 2) != b'\x0f\x0b'):
            return 0
        traps.append(ip.value)
        ip.value = base + trap_exit
        return -1

    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, handler_type]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    veh = k.AddVectoredExceptionHandler(1, handler)
    try:
        put(thunk, ui.build_viewport_draw_frontier(thunk, iat).finish())
        put(site + shift, rip(site + shift, 'e9', thunk))
        word(iat, base + spy)
        script(spy, [('b801000000', None), ('c3', None)])     # end_draw: status 1
        # Callee stub (stock 01A1FFA0): count and return to 005128E2.
        script(callee + shift, [('48ff05', f['calls']), ('c3', None)])
        for i, at in enumerate((site + 5 + shift, trap_exit)):
            script(at, [('48c705', f['exit'] - 4), (struct.pack('<I', i + 1).hex(), None),
                        ('488b25', f['rsp']), ('415f415e415d415c5f5e5d5bc3', None)])
        code = bytearray.fromhex('535556574154415541564157')
        start = harness

        def emit(op, dest=None):
            code.extend(bytes.fromhex(op) if dest is None else rip(start + len(code), op, dest))
        emit('488925', f['rsp'])
        emit('48bb' + struct.pack('<Q', base + hal).hex())
        emit('48bd' + struct.pack('<Q', base + frames).hex())
        emit('e9', site + shift)
        put(harness, code)
        run = C.CFUNCTYPE(None)(base + harness)

        def invoke(caller, parent_return, matrix=1, context=0):
            word(frames, base + frames + 0x100)          # [rbp] = parent frame
            word(frames + 8, base + caller + shift)      # [rbp+8] = 005126D0's caller
            word(frames + 0x108, base + parent_return + shift)
            word(hal + 0x258, matrix)
            word(hal + 0x9BA0, context)
            for n in ('exit', 'calls'):
                word(f[n], 0)
            n = len(traps)
            run()
            return word(f['exit']), word(f['calls']), len(traps) - n

        parent = ui.CALLER_RETURN
        # Viewport flush in the ordered parent: stock 01A1FFA0 call (served by its owner).
        assert invoke(0x00513495, parent, matrix=1) == (1, 1, 0)
        assert invoke(0x00513495, parent, matrix=0) == (1, 1, 0)
        # Foreign caller of 005126D0: stock replay.
        assert invoke(0x00400000, parent) == (1, 1, 0)
        return 3
    finally:
        k.RemoveVectoredExceptionHandler(veh)
        k.VirtualFree(C.c_void_p(base), 0, 0x8000)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    a = ap.parse_args()
    elf = Elf(a.elf)
    print('preflight windows', preflight(elf))
    n, code, imports, patches = install(lambda rva, count: elf.read(rva - 0x10000, count))
    assert n == len(mod.SITES) + len(mod.PUBLISH_TAPS) and list(imports) == [mod.EXPORT, mod.DEFAULT_TARGET_EXPORT, mod.PUBLISH_EXPORT], imports
    assert len(patches) == n and all(rva - 0x10000 in {va for va, *_ in mod.SITES} | {va for _, va, *_ in mod.PUBLISH_TAPS} for rva in patches)
    print('installed', n, 'thunks,', len(code), 'bytes')
    print('damaged windows refused', damaged(elf))
    print('ring rows', ring(elf))
    print('arena arm', arena_arm())
    print('default target thunk cases', default_target_thunk(elf))
    print('viewport draw thunk cases', viewport_draw_thunk(elf))
    print('all Scaleform HAL draw static fixtures passed')


if __name__ == '__main__':
    main()
