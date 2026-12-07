"""Verify native Bink patch windows and execute core emitted thunks, without a title boot."""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.ui import attach_ps5_bink_frames as movie
from tests.ui import test_ps5_prim_menugaps as stock
from tests.ui.test_ps5_ui_composite import Fixture

SHIFT = 0x10000


def preflight(elf, pe):
    stock.ELF = elf
    e, p = stock.elf_reader(), stock.pe_reader(pe)
    code = bytearray()
    sites = {}
    def record(site, original, thunk, opcode):
        assert opcode == b'\xe9' and site not in sites
        raw = bytes.fromhex(original)
        assert e(site - SHIFT, len(raw)) == raw, hex(site - SHIFT)
        sites[site] = (thunk, len(raw))
    movie.install(code, Fixture.CODE, (Fixture.IAT,) * len(movie.EXPORTS), 0x0F621028,
                  lambda site, n: p(site - SHIFT, n), record)
    spans = sorted((site, site + n) for site, (_, n) in sites.items())
    assert all(a[1] <= b[0] for a, b in zip(spans, spans[1:]))
    calls = [(0x004F6F15, 0x044764F0), (0x004F6A50, 0x044783F0),
             (0x04478D1F, 0x0447D0B0), (0x04478D57, 0x0448E9F0),
             (0x04478DA9, 0x044783F0), (0x089E0B64, 0x089E10A0),
             (0x02D20C4A, 0x089E0AB0), (0x052113E6, 0x089E0AB0)]
    for reader in e, p:
        for at, callee in calls:
            op, rel = struct.unpack('<Bi', reader(at, 5))
            assert (op, at + 5 + rel) == (0xE8, callee), hex(at)
        assert reader(0x0447862E, 3) == bytes.fromhex('894310')
        assert reader(0x0447863A, 10) == bytes.fromhex('c783e002000000000000')
    print(f'{len(sites)} non-overlapping patch windows; {len(calls)} call edges in ELF and baseline PE')
    return code, sites


def machine_code(code, sites):
    fx = Fixture()
    try:
        fx.put(fx.CODE, code)
        # RBP must be a readable synthetic stock frame: the direct success
        # rejoin also restores its wrapper's saved RBX/R14.
        frame = fx.base + fx.DATA + 0x700
        fx.word(fx.DATA + 0x700 - 0x78, 0x5588)
        fx.word(fx.DATA + 0x700 - 0x48, 0x0101)
        # The parent fixture installs a synthetic caller return word. Discard
        # it for mid-function cuts; for close entry retain the actual ABI.
        original_exit = fx.EXIT
        for name, continuation, regs, expected in (
            ('RetailBinkFrameCompleted', 'next', {'rbx': fx.base + fx.DATA + 0x300},
             [fx.base, fx.base + fx.DATA + 0x300]),
            ('RetailBinkRingRegistered', 'next', {'rbx': 0x12345678},
             [fx.base, 0x12345678]),
            ('RetailBinkOffscreenAuthor', 'RetailBinkOffscreenCpuTail', {'rbp': 0x12345678, 'r15': 0x9a},
             [fx.base, 0x9a, 0x12345678]),
            ('RetailBinkDirectAuthor', 'RetailBinkDirectCameraRestore', {'rbp': frame, 'rbx': 0x123456, 'r14': 0x7b000000},
             [fx.base, 0x7b123456, frame]),
            ('RetailBinkClose', 'next', {'rdi': 0x12345678}, [fx.base, 0x12345678]),
        ):
            site = movie.pe(name)
            thunk, n = sites[site]
            follow = site + n if continuation == 'next' else movie.pe(continuation)
            trampoline = fx.HARNESS + 0x100
            c = fx.cells
            prefix = [('488b25', c['rsp'])] if name != 'RetailBinkClose' else []
            fx.script(trampoline, prefix + [('488b2d', c['rbp']), ('4c8b35', c['r8']), ('4c8b3d', c['r9']), ('e9', thunk)])
            # Replace only the final harness jump.
            # Scan the fixture code for its terminating E9 relative to CODE.
            import ctypes
            raw = ctypes.string_at(fx.base + fx.HARNESS, 0x100)
            j = next(i for i in range(len(raw) - 4) if raw[i] == 0xE9
                     and fx.HARNESS + i + 5 + struct.unpack_from('<i', raw, i + 1)[0] in (fx.CODE, trampoline))
            fx.script(fx.HARNESS + j, [('e9', trampoline)])
            fx.stub(follow, site)
            if name == 'RetailBinkDirectAuthor':
                fx.script(follow, [('48891d', c['stock_ret']), ('4c8935', c['stock_rax']), ('e9', original_exit)])
            if name == 'RetailBinkFrameCompleted':
                fx.word(fx.DATA + 0x300 + 0x6cc, 0x1234)
                fx.script(follow, [('488905', fx.cells['stock_rax']), ('e9', original_exit)])
            fx.cell('status', 1)
            args = fx.invoke(**{k if k not in ('r14', 'r15') else {'r14':'r8','r15':'r9'}[k]: v for k,v in regs.items()})
            assert args['traps'] == 0 and args['native'] == 1, (name, args)
            assert args['args'][:len(expected)] == expected, (name, args)
            if name == 'RetailBinkFrameCompleted':
                assert fx.cell('stock_rax') == 0x1234, (name, args)
            elif name == 'RetailBinkDirectAuthor':
                assert fx.cell('stock_ret') == 0x5588 and fx.cell('stock_rax') == 0x0101, (name, args)
            else:
                assert args['marker'] == site, (name, args)
            fx.cell('status', 0)
            assert fx.invoke(**regs)['traps'] == 1, name
        # Each writer cut must call the original writer, pass R13 to the
        # receipt export, and restore the original writer result in EAX.
        for name, callee in [('RetailBinkSliceWriterCall', 'RetailBinkSliceWriter'),
                             ('RetailBinkAlternateSliceWriterCall', 'RetailBinkAlternateSliceWriter')]:
            site = movie.pe(name)
            thunk, n = sites[site]
            fx.script(trampoline, [('488b25', c['rsp']), ('4c8b2d', c['r8']), ('e9', thunk)])
            fx.script(movie.pe(callee), [('ff05', c['stock_hits']), ('b8efcdab00c3', None)])
            fx.script(site + n, [('488905', c['stock_rax']), ('e9', original_exit)])
            fx.cell('status', 1)
            got = fx.invoke(r8=0x456789)
            assert got['args'][:2] == [fx.base, 0x456789] and got['stock_hits'] == 1 and got['native'] == 1, got
            assert fx.cell('stock_rax') == 0xabcdef and got['traps'] == 0, got
        print('7 executable x64 cuts: stock values, native operands, continuations and refusal UD2 passed')
    finally:
        fx.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf', required=True, type=Path)
    parser.add_argument('--pe', required=True, type=Path)
    args = parser.parse_args()
    machine_code(*preflight(args.elf, args.pe))
